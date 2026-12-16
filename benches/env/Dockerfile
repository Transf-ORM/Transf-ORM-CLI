# Reference environment of benches/: every measurement runs in this image, on any
# machine (see benches/README.md, "Environment").
#
# Everything is pinned so that rebuilding the image later gives the same tools:
# - the Rust image by digest (rustc, cargo, Debian base);
# - the Debian packages through snapshot.debian.org at a fixed date.
#
# Any change here (digest, snapshot date, package list) changes the environment:
# bump BENCH_ENV_VERSION, and do not compare results across versions.

FROM docker.io/library/rust:1.99.1-slim-trixie@sha256:f6c4a35d21dbb3c89d7a8d056c193e94fc09037f2b58dd858b09c39a47dd02d7

ENV BENCH_ENV_VERSION=1

ARG SNAPSHOT=20261201T000000Z

RUN printf '%s\n' \
        'Types: deb' \
        "URIs: http://snapshot.debian.org/archive/debian/${SNAPSHOT}" \
        'Suites: trixie trixie-updates' \
        'Components: main' \
        'Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg' \
        '' \
        'Types: deb' \
        "URIs: http://snapshot.debian.org/archive/debian-security/${SNAPSHOT}" \
        'Suites: trixie-security' \
        'Components: main' \
        'Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg' \
        > /etc/apt/sources.list.d/debian.sources \
    && rm -f /etc/apt/sources.list \
    && apt-get -o Acquire::Check-Valid-Until=false update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        git \
        heaptrack \
        hyperfine \
        python3 \
        time \
        valgrind \
    && rm -rf /var/lib/apt/lists/* \
    && git config --system --add safe.directory '*'

ENV TRANSF_ORM_BENCH_ENV=${BENCH_ENV_VERSION} \
    SNAPSHOT=${SNAPSHOT}

WORKDIR /src
