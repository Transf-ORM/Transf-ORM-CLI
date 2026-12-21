//! `@default` values: nothing is lost or altered (#250).

use super::parse_schema;
use crate::pivot::table::{Column, Table};
use crate::pivot::types::{DefaultFn, DefaultValue, LiteralValue};
use crate::pivot::Schema;

/// Imports a model with an `id` and the given field declaration.
fn import(field: &str) -> Table {
    let input = format!(
        r#"
        datasource db {{ provider = "postgresql" url = env("DATABASE_URL") }}
        enum Role {{ USER ADMIN }}
        type Code = String @default(nanoid(10), map: "df_code")
        model M {{
          id Int @id
          {field}
        }}
        "#
    );
    let mut schema = parse_schema(&input).unwrap();

    // Every default must survive serialization
    let json = schema.to_canonical_json().unwrap();
    assert_eq!(Schema::from_json(&json).unwrap(), schema);
    schema.tables.remove(0)
}

fn column(field: &str) -> Column {
    import(field).columns.remove(1)
}

fn default_of(field: &str) -> DefaultValue {
    column(field).default.expect("the default was dropped")
}

fn custom(expr: &str) -> DefaultValue {
    DefaultValue::Function(DefaultFn::Custom {
        expr: expr.to_string(),
    })
}

fn string(s: &str) -> LiteralValue {
    LiteralValue::String(s.to_string())
}

#[test]
fn list_defaults() {
    let list = |items| DefaultValue::Literal(LiteralValue::List(items));
    assert_eq!(default_of("x String[] @default([])"), list(vec![]));
    assert_eq!(
        default_of("x Int[] @default([1, 2])"),
        list(vec![LiteralValue::Int(1), LiteralValue::Int(2)])
    );
    assert_eq!(
        default_of("x Role[] @default([USER, ADMIN])"),
        list(vec![string("USER"), string("ADMIN")])
    );
}

#[test]
fn unknown_functions_keep_their_arguments() {
    for call in [
        "sequence()",
        "sequence(start: 5, cache: 10)",
        "nanoid()",
        "nanoid(10)",
        "auto()",
        r#"custom("a\"b", [1, 2.0], nested(X))"#,
        // known functions with arguments the pivot does not model
        "uuid(9)",
        "now(3)",
    ] {
        assert_eq!(
            default_of(&format!("x String @default({call})")),
            custom(call)
        );
    }
}

#[test]
fn uuid_and_cuid_versions() {
    for (call, expected) in [
        ("uuid()", DefaultFn::Uuid),
        ("uuid(4)", DefaultFn::Uuid),
        ("uuid(7)", DefaultFn::UuidV7),
        ("cuid()", DefaultFn::Cuid),
        ("cuid(1)", DefaultFn::Cuid),
        ("cuid(2)", DefaultFn::Cuid2),
    ] {
        assert_eq!(
            default_of(&format!("x String @default({call})")),
            DefaultValue::Function(expected),
            "{call}"
        );
    }
}

#[test]
fn dbgenerated_without_expression() {
    assert_eq!(
        default_of("x Int @default(dbgenerated())"),
        DefaultValue::DbGenerated
    );
    assert_eq!(
        default_of(r#"x Int @default(dbgenerated(""))"#),
        DefaultValue::Raw(String::new())
    );
    assert_eq!(
        default_of(r#"x Int @default(dbgenerated("f(\"a\")"))"#),
        DefaultValue::Raw(r#"f("a")"#.to_string())
    );
}

#[test]
fn default_constraint_name() {
    let col = column(r#"x Int @default(0, map: "df_x")"#);
    assert_eq!(
        col.default,
        Some(DefaultValue::Literal(LiteralValue::Int(0)))
    );
    assert_eq!(col.default_constraint_name.as_deref(), Some("df_x"));

    let from_alias = column("x Code");
    assert_eq!(from_alias.default, Some(custom("nanoid(10)")));
    assert_eq!(
        from_alias.default_constraint_name.as_deref(),
        Some("df_code")
    );
}

#[test]
fn named_value_argument() {
    assert_eq!(
        default_of("x Int @default(value: 3)"),
        DefaultValue::Literal(LiteralValue::Int(3))
    );
}

#[test]
fn string_escapes_are_decoded() {
    for (psl, expected) in [
        (r#"a\"b"#, "a\"b"),
        (r"a\\nb", r"a\nb"),
        (r"a\nb\tc\rd", "a\nb\tc\rd"),
        (r"caf\u00e9", "café"),
        (r"\ud83d\ude00!", "😀!"),
        // invalid sequences are kept as written
        (r"\u12", r"\u12"),
        (r"\u+123", r"\u+123"),
        (r"\ud83d", r"\ud83d"),
        (r"\é", r"\é"),
        (r"\ué123", r"\ué123"),
    ] {
        assert_eq!(
            default_of(&format!(r#"x String @default("{psl}")"#)),
            DefaultValue::Literal(string(expected)),
            "{psl}"
        );
    }
}

#[test]
fn string_escapes_are_decoded_in_other_attributes() {
    let col = column(r#"x String @map("a\"b")"#);
    assert_eq!(col.db_name.as_deref(), Some("a\"b"));
}

#[test]
fn unmappable_default_is_recorded() {
    let table = import("x Int[] @default([f(1)])");
    assert_eq!(table.columns[1].default, None);
    let feature = &table.metadata.unknown_features[0];
    assert_eq!(feature.name, "prisma.field.x.default");
    assert_eq!(
        feature.value,
        serde_json::json!([{ "fn": "f", "args": [1] }])
    );
}

#[test]
fn column_json_is_unchanged_without_constraint_name() {
    let json = serde_json::to_value(column("x String @default(uuid())")).unwrap();
    assert!(json.get("defaultConstraintName").is_none());
    assert_eq!(
        json["default"],
        serde_json::json!({ "kind": "function", "value": "uuid" })
    );
    // Written by an older pivot, without the new key
    assert!(serde_json::from_value::<Column>(json).is_ok());
}
