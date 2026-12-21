//! Tables, columns, enums, defaults, behaviors and metadata.

use super::*;
use crate::pivot::metadata::OrmKind;
use crate::pivot::relation::RelationKind;
use crate::pivot::table::{Behavior, IndexType, SortDirection};
use crate::pivot::types::{DbHint, DefaultFn, DefaultValue, LiteralValue, ScalarType};

#[test]
fn detects_postgresql_database() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(schema.database, DatabaseKind::PostgreSql);
}

#[test]
fn parses_three_tables() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(schema.tables.len(), 3);
    assert_eq!(schema.tables[0].name, "User");
    assert_eq!(schema.tables[1].name, "Post");
    assert_eq!(schema.tables[2].name, "Tag");
}

#[test]
fn maps_table_db_names() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(schema.tables[0].db_name.as_deref(), Some("users"));
    assert_eq!(schema.tables[1].db_name.as_deref(), Some("posts"));
}

#[test]
fn nullable_and_unique() {
    let schema = parse_schema(SCHEMA).unwrap();
    let user = &schema.tables[0];
    let name_col = user.columns.iter().find(|c| c.name == "name").unwrap();
    assert!(name_col.nullable);
    assert!(user
        .unique_constraints
        .iter()
        .any(|u| u.columns == ["email"]));
}

#[test]
fn enum_column_and_default() {
    let schema = parse_schema(SCHEMA).unwrap();
    let user = &schema.tables[0];
    let role = user.columns.iter().find(|c| c.name == "role").unwrap();
    assert_eq!(
        role.col_type.scalar,
        ScalarType::Enum {
            name: "Role".to_string()
        }
    );
    assert_eq!(
        role.default,
        Some(DefaultValue::Literal(LiteralValue::String(
            "USER".to_string()
        )))
    );
}

#[test]
fn updated_at_behavior() {
    let schema = parse_schema(SCHEMA).unwrap();
    let user = &schema.tables[0];
    assert!(user
        .behaviors
        .iter()
        .any(|b| matches!(b, Behavior::UpdatedAt { column } if column == "updatedAt")));
}

#[test]
fn prisma_behaviors() {
    let input = r#"
        datasource db {
          provider = "postgresql"
          url      = env("DATABASE_URL")
        }
        model User {
          id        Int       @id @default(autoincrement())
          createdAt DateTime  @default(now())
          deletedAt DateTime?
          version   Int
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let user = &schema.tables[0];
    assert!(user.behaviors.iter().any(|b| matches!(
        b,
        Behavior::CreatedAt { column } if column == "createdAt"
    )));
    assert!(user.behaviors.iter().any(|b| matches!(
        b,
        Behavior::SoftDelete { column } if column == "deletedAt"
    )));
    assert!(user.behaviors.iter().any(|b| matches!(
        b,
        Behavior::Versioning { column } if column == "version"
    )));
}

#[test]
fn enum_values_parsed() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(schema.enums.len(), 1);
    let role = &schema.enums[0];
    assert_eq!(role.name, "Role");
    assert_eq!(role.values[0].name, "USER");
    assert_eq!(role.values[1].name, "ADMIN");
    assert_eq!(role.values[1].db_name.as_deref(), Some("admin"));
}

#[test]
fn source_orm_is_prisma() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(schema.tables[0].metadata.source_orm, Some(OrmKind::Prisma));
}

#[test]
fn scalar_array_field_sets_array_flag() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id   Int      @id
          tags String[]
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = &schema.tables[0];
    let tags = post.columns.iter().find(|c| c.name == "tags").unwrap();
    assert!(tags.col_type.array, "String[] should set array: true");
}

#[test]
fn db_schema_attribute() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Analytics {
          id Int @id
          @@schema("analytics")
        }
    "#;
    let schema = parse_schema(input).unwrap();
    assert_eq!(schema.tables[0].db_schema.as_deref(), Some("analytics"));
}

#[test]
fn model_ignore_stored_in_metadata() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Legacy {
          id Int @id
          @@ignore
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let table = &schema.tables[0];
    let feat = table
        .metadata
        .unknown_features
        .iter()
        .find(|f| f.name == "prisma.ignore");
    assert!(
        feat.is_some(),
        "@@ignore should produce unknown_feature 'prisma.ignore'"
    );
    assert_eq!(feat.unwrap().value, serde_json::json!(true));
}

#[test]
fn field_ignore_stored_in_metadata() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id     Int    @id
          secret String @ignore
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let table = &schema.tables[0];
    let feat = table
        .metadata
        .unknown_features
        .iter()
        .find(|f| f.name == "prisma.ignoredFields");
    assert!(feat.is_some());
    assert_eq!(feat.unwrap().value, serde_json::json!(["secret"]));
    // Column is still present (it exists in the DB)
    assert!(table.columns.iter().any(|c| c.name == "secret"));
}

#[test]
fn type_alias_inlined() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        type PostId = Int @id @default(autoincrement())
        model Post {
          id PostId
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = &schema.tables[0];
    let id_col = post.columns.iter().find(|c| c.name == "id").unwrap();
    assert_eq!(id_col.col_type.scalar, ScalarType::Int);
    assert_eq!(
        id_col.default,
        Some(DefaultValue::Function(DefaultFn::AutoIncrement))
    );
    assert!(post
        .primary_key
        .as_ref()
        .map(|pk| pk.columns.contains(&"id".to_string()))
        .unwrap_or(false));
}

#[test]
fn parse_full_test_schema() {
    let input = include_str!("../../../../../../test.prisma");
    let schema = parse_schema(input).expect("test.prisma should parse without error");
    // Database
    assert_eq!(schema.database, DatabaseKind::PostgreSql);
    // Tables
    let table_names: Vec<&str> = schema.tables.iter().map(|t| t.name.as_str()).collect();
    assert!(table_names.contains(&"User"), "User table missing");
    assert!(table_names.contains(&"Profile"), "Profile table missing");
    assert!(table_names.contains(&"Post"), "Post table missing");
    assert!(table_names.contains(&"Comment"), "Comment table missing");
    assert!(table_names.contains(&"Tag"), "Tag table missing");
    assert!(table_names.contains(&"Media"), "Media table missing");
    assert!(table_names.contains(&"Review"), "Review table missing");
    assert!(table_names.contains(&"Product"), "Product table missing");
    assert!(table_names.contains(&"Order"), "Order table missing");
    assert!(
        table_names.contains(&"OrderItem"),
        "OrderItem table missing"
    );
    assert!(table_names.contains(&"Event"), "Event table missing");
    // Enums
    assert_eq!(schema.enums.len(), 3);
    // View
    assert_eq!(schema.views.len(), 1);
    assert_eq!(schema.views[0].name, "UserStats");
    // Type alias inlining: User.id comes from `type UuidPk = String @db.Uuid`
    let user = schema.tables.iter().find(|t| t.name == "User").unwrap();
    let user_id = user.columns.iter().find(|c| c.name == "id").unwrap();
    assert_eq!(user_id.col_type.scalar, ScalarType::Uuid);
    assert_eq!(user_id.col_type.db_hint, Some(DbHint::Uuid));
    assert!(user
        .primary_key
        .as_ref()
        .map(|pk| pk.columns.contains(&"id".to_string()))
        .unwrap_or(false));
    // @@schema
    assert_eq!(user.db_schema.as_deref(), Some("public"));
    let product = schema.tables.iter().find(|t| t.name == "Product").unwrap();
    assert_eq!(product.db_schema.as_deref(), Some("shop"));
    let event = schema.tables.iter().find(|t| t.name == "Event").unwrap();
    assert_eq!(event.db_schema.as_deref(), Some("analytics"));
    // @@ignore on Event
    assert!(event
        .metadata
        .unknown_features
        .iter()
        .any(|f| f.name == "prisma.ignore"));
    // @ignore on Post.internalNote — column still present
    let post = schema.tables.iter().find(|t| t.name == "Post").unwrap();
    assert!(post.columns.iter().any(|c| c.name == "internalNote"));
    assert!(post
        .metadata
        .unknown_features
        .iter()
        .any(|f| f.name == "prisma.ignoredFields"));
    // Post.tags String[] — scalar array
    let user_tags = user.columns.iter().find(|c| c.name == "tags").unwrap();
    assert!(user_tags.col_type.array);
    // Implicit M2M Post ↔ Tag
    assert!(post
        .relations
        .iter()
        .any(|r| matches!(&r.kind, RelationKind::ManyToMany { implicit, .. } if *implicit)));
    // Named relations Review → User (two distinct)
    let review = schema.tables.iter().find(|t| t.name == "Review").unwrap();
    assert_eq!(review.foreign_keys.len(), 2);
    // Composite PK on OrderItem
    let order_item = schema
        .tables
        .iter()
        .find(|t| t.name == "OrderItem")
        .unwrap();
    let pk = order_item.primary_key.as_ref().unwrap();
    assert!(pk.columns.contains(&"orderId".to_string()));
    assert!(pk.columns.contains(&"productId".to_string()));
    // @@fulltext on Post
    assert!(post
        .indexes
        .iter()
        .any(|i| matches!(&i.index_type, Some(IndexType::Custom { name }) if name == "fulltext")));
    // @@index with sort on User
    let user_idx = user
        .indexes
        .iter()
        .find(|i| i.columns.iter().any(|c| c.column == "createdAt"))
        .unwrap();
    assert_eq!(user_idx.columns[0].sort, SortDirection::Desc);
    // @@index(map: ...) keeps the SQL name (#234)
    assert_eq!(user_idx.name.as_deref(), Some("idx_users_created_at"));
    // @db.Decimal(12, 2) on User.balance
    let balance = user.columns.iter().find(|c| c.name == "balance").unwrap();
    assert_eq!(
        balance.col_type.db_hint,
        Some(DbHint::Numeric {
            precision: 12,
            scale: 2
        })
    );
    assert_eq!(
        balance.col_type.scalar,
        ScalarType::Decimal {
            precision: 12,
            scale: 2
        }
    );
    // @db.JsonB on User.metadata: scalar JsonB, no Custom hint
    let metadata = user.columns.iter().find(|c| c.name == "metadata").unwrap();
    assert_eq!(metadata.col_type.scalar, ScalarType::JsonB);
    assert_eq!(metadata.col_type.db_hint, None);
    // @db.Date on Profile.birthDate
    let profile = schema.tables.iter().find(|t| t.name == "Profile").unwrap();
    let birth = profile
        .columns
        .iter()
        .find(|c| c.name == "birthDate")
        .unwrap();
    assert_eq!(birth.col_type.scalar, ScalarType::Date);
    // @db.Timestamptz on Event.happenedAt (PostgreSQL default precision 6)
    let happened = event
        .columns
        .iter()
        .find(|c| c.name == "happenedAt")
        .unwrap();
    assert_eq!(
        happened.col_type.scalar,
        ScalarType::Timestamp {
            precision: 6,
            with_timezone: true
        }
    );
    // @db.Timestamp(0) on Order.shippedAt
    let order = schema.tables.iter().find(|t| t.name == "Order").unwrap();
    let shipped = order
        .columns
        .iter()
        .find(|c| c.name == "shippedAt")
        .unwrap();
    assert_eq!(
        shipped.col_type.scalar,
        ScalarType::Timestamp {
            precision: 0,
            with_timezone: false
        }
    );
    // No native type of test.prisma falls back to an opaque Custom hint
    for table in &schema.tables {
        for col in &table.columns {
            assert!(
                !matches!(col.col_type.db_hint, Some(DbHint::Custom { .. })),
                "{}.{} has a Custom hint",
                table.name,
                col.name
            );
        }
    }
    // @db.Inet on User.ipAddress
    let ip = user.columns.iter().find(|c| c.name == "ipAddress").unwrap();
    assert_eq!(ip.col_type.db_hint, Some(DbHint::Inet));
    // Unsupported("hstore") on Profile.rawConfig
    let raw_config = profile
        .columns
        .iter()
        .find(|c| c.name == "rawConfig")
        .unwrap();
    assert!(
        matches!(&raw_config.col_type.scalar, ScalarType::Unsupported { type_name } if type_name == "hstore")
    );
    // Round-trip through JSON
    let json = schema.to_canonical_json().expect("serialization failed");
    let restored = crate::pivot::Schema::from_json(&json).expect("deserialization failed");
    assert_eq!(schema, restored);
}

#[test]
fn unknown_block_attr_preserved_in_metadata() {
    // Any @@attr not explicitly handled must land in unknown_features, not be silently dropped.
    // This ensures future Prisma attributes (and custom generator plugins) survive round-trips.
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id Int @id
          @@shardKey([id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let table = &schema.tables[0];
    let feat = table
        .metadata
        .unknown_features
        .iter()
        .find(|f| f.name == "prisma.shardKey");
    assert!(
        feat.is_some(),
        "@@shardKey should be preserved as unknown_feature 'prisma.shardKey'"
    );
}

#[test]
fn unknown_field_attr_preserved_in_metadata() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id    Int    @id
          email String @omit
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let table = &schema.tables[0];
    let feat = table
        .metadata
        .unknown_features
        .iter()
        .find(|f| f.name == "prisma.field.email.omit");
    assert!(
        feat.is_some(),
        "@omit should be preserved as unknown_feature 'prisma.field.email.omit'"
    );
    // Column must still be present in the IR (it exists in the DB)
    assert!(table.columns.iter().any(|c| c.name == "email"));
}

#[test]
fn string_escape_sequences_in_map_and_default() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id    Int    @id
          label String @default("hello \"world\"") @map("post_label")
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let col = schema.tables[0]
        .columns
        .iter()
        .find(|c| c.name == "label")
        .unwrap();
    assert!(
        col.default.is_some(),
        "escaped-quote default should parse without error"
    );
    assert_eq!(col.db_name.as_deref(), Some("post_label"));
}
