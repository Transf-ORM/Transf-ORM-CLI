//! Attributes and arguments are mapped or recorded, never dropped (#254).

use pest::iterators::Pair;
use pest::Parser;
use serde_json::{json, Value};

use super::parse_schema;
use super::parser::{PrismaParser, Rule};
use crate::pivot::metadata::OrmMetadata;
use crate::pivot::Schema;

fn import(body: &str) -> Schema {
    let datasource = r#"datasource db { provider = "postgresql" url = env("DATABASE_URL") }"#;
    parse_schema(&format!("{datasource}\n{body}")).unwrap()
}

/// Recorded features as `(name, value)`.
fn features(metadata: &OrmMetadata) -> Vec<(&str, Value)> {
    metadata
        .unknown_features
        .iter()
        .map(|f| (f.name.as_str(), f.value.clone()))
        .collect()
}

/// Features recorded on a model with an `id` and the given lines.
fn model_features(lines: &str) -> Vec<(String, Value)> {
    let schema = import(&format!("model M {{\n id Int @id\n {lines}\n}}"));
    features(&schema.tables[0].metadata)
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

fn feature(name: &str, value: Value) -> Vec<(String, Value)> {
    vec![(name.to_string(), value)]
}

#[test]
fn type_alias_attributes() {
    let schema = import(
        r#"
        type Email = String @custom.attr @map("mail") @ignore @db.VarChar(10) @id(foo: 1)
        model A {
          e Email
          f Email @custom.attr(2) @db.VarChar(20) @id
        }
        "#,
    );
    let table = &schema.tables[0];
    assert_eq!(table.columns[0].db_name.as_deref(), Some("mail"));
    assert_eq!(
        features(&table.metadata),
        [
            ("prisma.field.e.custom.attr", json!(true)),
            ("prisma.field.e.id.args", json!({ "foo": 1 })),
            // The attributes of the field replace the ones of the alias
            ("prisma.field.f.custom.attr", json!(2)),
            ("prisma.ignoredFields", json!(["e", "f"])),
        ]
    );
}

#[test]
fn relation_field_attributes() {
    let schema = import(
        r#"
        model A {
          id  Int  @id
          b   B?   @relation(fields: [bId], references: [id], foo: 1, onDelete: Nope) @ignore @custom
          bId Int? @unique
        }
        model B {
          id Int @id
          a  A?  @relation(map: "unused")
        }
        "#,
    );
    let a = &schema.tables[0];
    // `@ignore` hides the field from the client: the constraint is still in the database
    assert_eq!(a.foreign_keys.len(), 1);
    assert_eq!(
        features(&a.metadata),
        [
            (
                "prisma.field.b.relation.args",
                json!({ "foo": 1, "onDelete": "Nope" })
            ),
            ("prisma.field.b.custom", json!(true)),
            ("prisma.ignoredFields", json!(["b"])),
        ]
    );
    assert_eq!(
        features(&schema.tables[1].metadata),
        [("prisma.field.a.relation.args", json!({ "map": "unused" }))]
    );
}

#[test]
fn unknown_arguments_of_field_attributes() {
    for (field, name, value) in [
        (
            "x Int @unique(sort: Desc)",
            "unique.args",
            json!({ "sort": "Desc" }),
        ),
        ("x DateTime @updatedAt(y)", "updatedAt.args", json!("y")),
        (
            "x Int @default(1, foo: 2)",
            "default.args",
            json!({ "foo": 2 }),
        ),
        (
            r#"x Int @map("y", 1, 2)"#,
            "map.args",
            json!({ "_": 1, "_1": 2 }),
        ),
        ("x Int @ignore(1)", "ignore.args", json!(1)),
        ("x String @db.VarChar(5, 6)", "db.VarChar.args", json!(6)),
        ("x String @db.Text(5)", "db.Text.args", json!(5)),
        ("x String @db.Geometry(5)", "db.Geometry.args", json!(5)),
        // No hint without a length: the attribute itself would be lost
        ("x String @db.Char", "db.Char", json!(true)),
        ("x Decimal @db.Decimal(9)", "db.Decimal", json!(9)),
    ] {
        let recorded = model_features(field);
        let expected = feature(&format!("prisma.field.x.{name}"), value);
        assert!(recorded.starts_with(&expected), "{field}: {recorded:?}");
    }
}

#[test]
fn unknown_arguments_of_block_attributes() {
    for (attr, name, value) in [
        (r#"@@map("m", foo: 1)"#, "map.args", json!({ "foo": 1 })),
        (r#"@@schema("s", 1)"#, "schema.args", json!(1)),
        (
            r#"@@id([id], name: "k")"#,
            "id.args",
            json!({ "name": "k" }),
        ),
        (
            "@@id([id(sort: Desc)])",
            "id.args",
            json!([{ "fn": "id", "args": [{ "sort": "Desc" }] }]),
        ),
        (
            "@@unique(fields: [id], clustered: true)",
            "unique[0].args",
            json!({ "clustered": true }),
        ),
        (
            r#"@@index([id], map: "a", name: "b")"#,
            "index[0].args",
            json!({ "name": "b" }),
        ),
        (
            "@@index([id])\n @@index([id], foo: 1)",
            "index[1].args",
            json!({ "foo": 1 }),
        ),
        (
            "@@index([id(foo: 1)])",
            "index[0].args",
            json!([{ "fn": "id", "args": [{ "foo": 1 }] }]),
        ),
        (
            "@@fulltext([id], type: Gin)",
            "fulltext[0].args",
            json!({ "type": "Gin" }),
        ),
    ] {
        let value = match value {
            // `clustered: true` is an identifier in the grammar
            Value::Object(o) if o.contains_key("clustered") => json!({ "clustered": "true" }),
            v => v,
        };
        assert_eq!(
            model_features(attr),
            feature(&format!("prisma.{name}"), value),
            "{attr}"
        );
    }
}

#[test]
fn known_arguments_are_not_recorded() {
    let lines = r#"
        a Int     @unique(map: "u") @map("aa") @default(1)
        b Decimal @db.Decimal(10, 2)
        c Json    @db.JsonB
        d DateTime @db.Timestamptz(3) @updatedAt
        @@unique(fields: [a, b], map: "ab")
        @@index([a(sort: Desc, length: 3, ops: raw("x"))], type: Gin, name: "i", clustered: true)
        @@fulltext([a], map: "f")
        @@map("m")
        @@schema("s")
    "#;
    assert_eq!(model_features(lines), []);
}

#[test]
fn enum_attributes() {
    let schema = import(
        r#"
        enum Role {
          USER  @map("user", 1) @label("User")
          ADMIN
          @@map("roles")
          @@custom(foo: 1)
        }
        "#,
    );
    let role = &schema.enums[0];
    assert_eq!(role.db_name.as_deref(), Some("roles"));
    assert_eq!(
        features(&role.metadata),
        [
            ("prisma.value.USER.map.args", json!(1)),
            ("prisma.value.USER.label", json!("User")),
            ("prisma.custom", json!({ "foo": 1 })),
        ]
    );
}

#[test]
fn enum_without_metadata_still_deserializes() {
    let schema = import("enum Role { USER }");
    let mut json = serde_json::to_value(&schema).unwrap();
    json["enums"][0].as_object_mut().unwrap().remove("metadata");
    let old: Schema = serde_json::from_value(json).unwrap();
    assert_eq!(old.enums[0].metadata, OrmMetadata::default());
}

#[test]
fn view_field_attributes() {
    let schema = import(
        r#"
        type Key = String @unique
        view V {
          a Int @unique @map("aa") @db.SmallInt
          b Key
        }
        "#,
    );
    assert_eq!(
        features(&schema.views[0].metadata),
        [
            ("prisma.field.a.unique", json!(true)),
            ("prisma.field.a.db.SmallInt", json!(true)),
            ("prisma.field.b.unique", json!(true)),
        ]
    );
}

/// Byte ranges of the attributes and attribute arguments (nested ones included) under
/// `pair`. The range of an argument includes the comma that separates it from the others.
fn removable_ranges(pair: Pair<Rule>, input: &str, ranges: &mut Vec<(usize, usize)>) {
    let span = pair.as_span();
    match pair.as_rule() {
        Rule::field_attribute | Rule::block_attribute => ranges.push((span.start(), span.end())),
        Rule::argument => {
            let after = &input[span.end()..];
            let before = input[..span.start()].trim_end();
            ranges.push(if after.trim_start().starts_with(',') {
                (span.start(), span.end() + after.find(',').unwrap() + 1)
            } else if before.ends_with(',') {
                (before.len() - 1, span.end())
            } else {
                (span.start(), span.end())
            });
        }
        _ => {}
    }
    for child in pair.into_inner() {
        removable_ranges(child, input, ranges);
    }
}

/// Removing any attribute or argument of `test.prisma` must change the pivot: if it does
/// not, the importer dropped it.
#[test]
fn every_attribute_of_test_prisma_reaches_the_pivot() {
    /// Text that says nothing more than the rest of the schema: the relation name on the
    /// list side (the pivot reads it on the foreign key side) and the default sort order.
    const REDUNDANT: &[&str] = &[
        r#": @relation("ReviewAuthor")"#,
        r#": "ReviewAuthor""#,
        r#": @relation("ReviewTarget")"#,
        r#": "ReviewTarget""#,
        r#": @relation("CommentReplies")"#,
        r#": "CommentReplies""#,
        ": sort: Asc",
    ];

    let input = include_str!("../../../../../test.prisma");
    let reference = parse_schema(input).unwrap();
    let mut ranges = Vec::new();
    for pair in PrismaParser::parse(Rule::schema, input).unwrap() {
        removable_ranges(pair, input, &mut ranges);
    }
    assert!(ranges.len() > 250, "only {} ranges found", ranges.len());

    let dropped: Vec<String> = ranges
        .into_iter()
        .filter(|&(start, end)| {
            let without = format!("{}{}", &input[..start], &input[end..]);
            parse_schema(&without).unwrap() == reference
        })
        .map(|(start, end)| {
            let line = input[..start].lines().count();
            format!("line {line}: {}", input[start..end].trim())
        })
        .filter(|text| !REDUNDANT.iter().any(|r| text.ends_with(r)))
        .collect();
    assert!(dropped.is_empty(), "lost by the importer: {dropped:#?}");
}
