//! `@@index` and `@@fulltext`: names and arguments.

use super::*;
use crate::pivot::table::{IndexType, SortDirection};

#[test]
fn index_with_sort_and_type() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id    Int    @id
          title String
          body  String
          @@index([title(sort: Asc), body(sort: Desc)], type: Hash)
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let idx = &schema.tables[0].indexes[0];
    assert_eq!(idx.columns[0].sort, SortDirection::Asc);
    assert_eq!(idx.columns[1].sort, SortDirection::Desc);
    assert!(matches!(idx.index_type, Some(IndexType::Hash)));
}

#[test]
fn index_constraint_names() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id    Int    @id(map: "pk_user")
          email String
          name  String
          @@unique(fields: [email, name], map: "uq_user_email_name")
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let table = &schema.tables[0];
    assert_eq!(
        table.primary_key.as_ref().unwrap().name.as_deref(),
        Some("pk_user")
    );
    let uq = table
        .unique_constraints
        .iter()
        .find(|u| u.columns.contains(&"email".to_string()))
        .unwrap();
    assert_eq!(uq.name.as_deref(), Some("uq_user_email_name"));
}

#[test]
fn fulltext_index() {
    let input = r#"
        datasource db { provider = "mysql" url = env("DATABASE_URL") }
        model Post {
          id    Int    @id
          title String
          body  String
          @@fulltext([title, body])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let idx = schema.tables[0]
        .indexes
        .iter()
        .find(|i| matches!(&i.index_type, Some(IndexType::Custom { name }) if name == "fulltext"));
    assert!(
        idx.is_some(),
        "@@fulltext should produce a 'fulltext' index"
    );
    assert_eq!(idx.unwrap().columns.len(), 2);
}

/// Parse a model `M` with the given body under the given provider and return its indexes.
fn indexes(provider: &str, body: &str) -> Vec<crate::pivot::table::Index> {
    let input = format!(
        "datasource db {{ provider = \"{provider}\" url = env(\"DATABASE_URL\") }}\nmodel M {{\n  id Int @id\n{body}\n}}\n"
    );
    parse_schema(&input).unwrap().tables[0].indexes.clone()
}

#[test]
fn index_name_comes_from_map() {
    let idx = indexes("postgresql", "a Int\n@@index([a], map: \"idx_a\")");
    assert_eq!(idx[0].name.as_deref(), Some("idx_a"));
}

#[test]
fn index_name_falls_back_to_name_and_map_wins() {
    let idx = indexes("postgresql", "a Int\n@@index([a], name: \"old_a\")");
    assert_eq!(idx[0].name.as_deref(), Some("old_a"));
    let idx = indexes(
        "postgresql",
        "a Int\n@@index([a], name: \"old_a\", map: \"idx_a\")",
    );
    assert_eq!(idx[0].name.as_deref(), Some("idx_a"));
    let idx = indexes("postgresql", "a Int\n@@index([a])");
    assert_eq!(idx[0].name, None);
}

#[test]
fn fulltext_name_comes_from_map() {
    let idx = indexes(
        "mysql",
        "title String\nbody String\n@@fulltext([title, body], map: \"ft_idx\")",
    );
    assert_eq!(idx[0].name.as_deref(), Some("ft_idx"));
}

#[test]
fn index_column_prefix_length() {
    let idx = indexes(
        "mysql",
        "title String\n@@index([title(length: 10, sort: Desc)])",
    );
    assert_eq!(idx[0].columns[0].length, Some(10));
    assert_eq!(idx[0].columns[0].sort, SortDirection::Desc);
}

#[test]
fn index_column_operator_class() {
    let idx = indexes(
        "postgresql",
        "data Json\nname String\nn Int\n@@index([data(ops: JsonbPathOps)], type: Gin)\n@@index([name(ops: raw(\"gin_trgm_ops\"))], type: Gin)\n@@index([n(ops: Int4MinMaxMultiOps)], type: Brin)",
    );
    assert_eq!(idx[0].columns[0].ops.as_deref(), Some("jsonb_path_ops"));
    assert_eq!(idx[1].columns[0].ops.as_deref(), Some("gin_trgm_ops"));
    assert_eq!(
        idx[2].columns[0].ops.as_deref(),
        Some("int4_minmax_multi_ops")
    );
}

#[test]
fn index_clustered() {
    let idx = indexes(
        "sqlserver",
        "a Int\nb Int\n@@index([a], clustered: true)\n@@index([b])",
    );
    assert!(idx[0].clustered);
    assert!(!idx[1].clustered);
}
