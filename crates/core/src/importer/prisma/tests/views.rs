//! `view` blocks.

use super::*;

#[test]
fn view_block_parsed() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        view UserView {
          id    Int
          email String
          @@map("v_users")
          @@schema("reporting")
        }
    "#;
    let schema = parse_schema(input).unwrap();
    assert_eq!(schema.views.len(), 1);
    let view = &schema.views[0];
    assert_eq!(view.name, "UserView");
    assert_eq!(view.db_name.as_deref(), Some("v_users"));
    assert_eq!(view.db_schema.as_deref(), Some("reporting"));
    assert_eq!(view.columns.len(), 2);
    assert_eq!(view.columns[0].name, "id");
    assert!(!view.updatable);
}
