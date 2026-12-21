//! `@id`, `@@id`, `@unique` and `@@unique`.

use super::*;
use crate::pivot::types::{DefaultFn, DefaultValue};

#[test]
fn user_primary_key_and_default() {
    let schema = parse_schema(SCHEMA).unwrap();
    let user = &schema.tables[0];
    let pk = user.primary_key.as_ref().unwrap();
    assert_eq!(pk.columns, ["id"]);
    let id_col = user.columns.iter().find(|c| c.name == "id").unwrap();
    assert_eq!(
        id_col.default,
        Some(DefaultValue::Function(DefaultFn::AutoIncrement))
    );
    assert!(!id_col.nullable);
}

#[test]
fn compound_id_and_unique_keep_columns_with_arguments() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "mysql" url = env("DATABASE_URL") }
        model M {
          a Int
          b Int
          c String
          d String
          @@id([a(sort: Desc), b], map: "pk_m")
          @@unique([c(length: 10), d(sort: Desc)], map: "uq_cd")
          @@unique(fields: [d(sort: Asc), c])
        }
        "#,
    )
    .unwrap();
    let m = &schema.tables[0];
    let pk = m.primary_key.as_ref().unwrap();
    assert_eq!(pk.columns, ["a", "b"]);
    assert_eq!(pk.name.as_deref(), Some("pk_m"));
    assert_eq!(m.unique_constraints[0].columns, ["c", "d"]);
    assert_eq!(m.unique_constraints[0].name.as_deref(), Some("uq_cd"));
    assert_eq!(m.unique_constraints[1].columns, ["d", "c"]);
}

#[test]
fn field_unique_keeps_its_map_name() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        type Email = String @unique(map: "uq_alias")
        model U {
          id     Int    @id(map: "pk_u")
          email  String @unique(map: "uq_email")
          handle String @unique
          backup Email
        }
        "#,
    )
    .unwrap();
    let u = &schema.tables[0];
    let name_of = |col: &str| {
        u.unique_constraints
            .iter()
            .find(|c| c.columns == [col])
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(name_of("email").as_deref(), Some("uq_email"));
    assert_eq!(name_of("handle"), None);
    assert_eq!(name_of("backup").as_deref(), Some("uq_alias"));
    assert_eq!(
        u.primary_key.as_ref().unwrap().name.as_deref(),
        Some("pk_u")
    );
}
