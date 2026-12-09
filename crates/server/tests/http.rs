//! Integration tests of the HTTP API, through a real HTTP client.
//!
//! Each test starts the server on a free local port, sends requests with
//! `reqwest`, then shuts the server down gracefully.

use std::net::SocketAddr;

use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, Response, StatusCode};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// A server running in the background for the duration of a test.
struct TestServer {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    handle: JoinHandle<std::io::Result<()>>,
}

impl TestServer {
    /// Starts the server on an ephemeral port of `127.0.0.1`.
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel();
        let handle = tokio::spawn(transf_orm_server::serve(listener, async {
            let _ = stopped.await;
        }));
        Self { addr, stop, handle }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// Stops the server and checks it shut down without error.
    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.handle.await.unwrap().unwrap();
    }
}

/// Asserts the response is JSON and returns its status and parsed body.
async fn json_response(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert!(
        content_type.starts_with("application/json"),
        "expected a JSON response, got content-type {content_type:?}"
    );
    (status, response.json().await.unwrap())
}

#[tokio::test]
async fn health_returns_200_ok() {
    let server = TestServer::start().await;

    let response = Client::new()
        .get(server.url("/health"))
        .send()
        .await
        .unwrap();
    let (status, body) = json_response(response).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));

    server.stop().await;
}

#[tokio::test]
async fn unknown_route_returns_404_json() {
    let server = TestServer::start().await;

    let response = Client::new()
        .get(server.url("/does-not-exist"))
        .send()
        .await
        .unwrap();
    let (status, body) = json_response(response).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        body,
        json!({
            "error": "not_found",
            "message": "No route for GET /does-not-exist",
        })
    );

    server.stop().await;
}

#[tokio::test]
async fn wrong_method_returns_405_json() {
    let server = TestServer::start().await;

    let response = Client::new()
        .post(server.url("/health"))
        .send()
        .await
        .unwrap();
    let (status, body) = json_response(response).await;

    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        body,
        json!({
            "error": "method_not_allowed",
            "message": "POST is not allowed on /health",
        })
    );

    server.stop().await;
}

#[tokio::test]
async fn server_handles_concurrent_clients() {
    let server = TestServer::start().await;
    let client = Client::new();

    let requests: Vec<_> = (0..10)
        .map(|_| tokio::spawn(client.get(server.url("/health")).send()))
        .collect();
    for request in requests {
        assert_eq!(request.await.unwrap().unwrap().status(), StatusCode::OK);
    }

    server.stop().await;
}
