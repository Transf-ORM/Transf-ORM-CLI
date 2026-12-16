use super::*;
use crate::pivot::metadata::OrmKind;
use crate::pivot::relation::{ReferentialAction, RelationKind};
use crate::pivot::table::{Behavior, IndexType, SortDirection};
use crate::pivot::types::{ColumnType, DbHint, DefaultFn, DefaultValue, LiteralValue, ScalarType};
const SCHEMA: &str = r#"
    datasource db {
      provider = "postgresql"
      url      = env("DATABASE_URL")
    }
    generator client {
      provider = "prisma-client-js"
    }
    model User {
      id        Int      @id @default(autoincrement())
      email     String   @unique @db.VarChar(255)
      name      String?
      role      Role     @default(USER)
      posts     Post[]
      updatedAt DateTime @updatedAt @map("updated_at")
      @@map("users")
    }
    model Post {
      id        Int     @id @default(autoincrement())
      title     String  @db.VarChar(255)
      content   String?
      published Boolean @default(false)
      authorId  Int
      author    User    @relation(fields: [authorId], references: [id], onDelete: Cascade)
      tags      Tag[]
      @@index([title])
      @@map("posts")
    }
    model Tag {
      id    Int    @id @default(autoincrement())
      name  String @unique
      posts Post[]
      @@map("tags")
    }
    enum Role {
      USER
      ADMIN @map("admin")
    }
"#;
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
fn varchar_db_hint_preserved() {
    let schema = parse_schema(SCHEMA).unwrap();
    let user = &schema.tables[0];
    let email = user.columns.iter().find(|c| c.name == "email").unwrap();
    assert_eq!(
        email.col_type.db_hint,
        Some(DbHint::VarChar { length: Some(255) })
    );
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
fn post_has_foreign_key_and_index() {
    let schema = parse_schema(SCHEMA).unwrap();
    let post = &schema.tables[1];
    let fk = post
        .foreign_keys
        .iter()
        .find(|fk| fk.referenced_table == "User")
        .unwrap();
    assert_eq!(fk.columns, ["authorId"]);
    assert_eq!(fk.referenced_columns, ["id"]);
    assert_eq!(fk.on_delete, Some(ReferentialAction::Cascade));
    assert!(post
        .indexes
        .iter()
        .any(|i| i.columns.iter().any(|c| c.column == "title")));
}
#[test]
fn implicit_m2m_post_tag() {
    let schema = parse_schema(SCHEMA).unwrap();
    let post = &schema.tables[1];
    let m2m = post
        .relations
        .iter()
        .find(|r| matches!(&r.kind, RelationKind::ManyToMany { implicit, .. } if *implicit));
    assert!(m2m.is_some(), "Post should have an implicit M2M relation");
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
fn db_decimal_two_args() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Order {
          id    Int     @id
          price Decimal @db.Decimal(10, 2)
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let col = schema.tables[0]
        .columns
        .iter()
        .find(|c| c.name == "price")
        .unwrap();
    assert_eq!(
        col.col_type.db_hint,
        Some(DbHint::Numeric {
            precision: 10,
            scale: 2
        })
    );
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
#[test]
fn db_type_hints_uuid_and_date() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Event {
          id        String   @id @db.Uuid
          happenedOn DateTime @db.Date
          startTime DateTime @db.Time(3)
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let cols = &schema.tables[0].columns;
    let id = cols.iter().find(|c| c.name == "id").unwrap();
    assert_eq!(id.col_type.db_hint, Some(DbHint::Uuid));
    let date = cols.iter().find(|c| c.name == "happenedOn").unwrap();
    assert_eq!(date.col_type.db_hint, Some(DbHint::Date));
    let time = cols.iter().find(|c| c.name == "startTime").unwrap();
    assert_eq!(time.col_type.db_hint, Some(DbHint::Time { precision: 3 }));
}
#[test]
fn parse_full_test_schema() {
    let input = include_str!("../../../../../test.prisma");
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
fn named_relation_cardinality() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id            Int    @id
          writtenPosts  Post[] @relation("WrittenPosts")
          favoritePosts Post[] @relation("FavoritePosts")
        }
        model Post {
          id              Int  @id
          authorId        Int
          favoritedById   Int?
          author          User  @relation("WrittenPosts",  fields: [authorId],      references: [id])
          favoritedBy     User? @relation("FavoritePosts", fields: [favoritedById], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = &schema.tables[1];
    // Both FKs present
    assert_eq!(post.foreign_keys.len(), 2);
    // Both relations present and named
    let written = post
        .relations
        .iter()
        .find(|r| r.name.as_deref() == Some("WrittenPosts"));
    let favorite = post
        .relations
        .iter()
        .find(|r| r.name.as_deref() == Some("FavoritePosts"));
    assert!(
        written.is_some(),
        "WrittenPosts relation must exist on Post"
    );
    assert!(
        favorite.is_some(),
        "FavoritePosts relation must exist on Post"
    );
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
fn relation_map_populates_fk_name() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id       Int  @id
          authorId Int
          author   User @relation(fields: [authorId], references: [id], map: "fk_posts_author")
        }
        model User { id Int @id posts Post[] }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = schema.tables.iter().find(|t| t.name == "Post").unwrap();
    let fk = post
        .foreign_keys
        .iter()
        .find(|fk| fk.referenced_table == "User")
        .unwrap();
    assert_eq!(fk.name.as_deref(), Some("fk_posts_author"));
}
#[test]
fn relation_without_map_has_no_fk_name() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id       Int  @id
          authorId Int
          author   User @relation(fields: [authorId], references: [id])
        }
        model User { id Int @id posts Post[] }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = schema.tables.iter().find(|t| t.name == "Post").unwrap();
    let fk = post
        .foreign_keys
        .iter()
        .find(|fk| fk.referenced_table == "User")
        .unwrap();
    assert_eq!(fk.name, None);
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

/// Kinds of the relations of `table` towards `other`, by relation name.
fn relation_kinds<'a>(
    schema: &'a crate::pivot::Schema,
    table: &str,
    other: &str,
) -> Vec<(Option<&'a str>, &'a RelationKind)> {
    schema
        .tables
        .iter()
        .find(|t| t.name == table)
        .unwrap()
        .relations
        .iter()
        .filter(|r| r.from_table == other || r.to_table == other)
        .map(|r| (r.name.as_deref(), &r.kind))
        .collect()
}

#[test]
fn one_to_many_has_the_same_kind_on_both_sides() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id    Int    @id
          posts Post[]
        }
        model Post {
          id       Int  @id
          authorId Int
          author   User @relation(fields: [authorId], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    for (table, other) in [("User", "Post"), ("Post", "User")] {
        assert_eq!(
            relation_kinds(&schema, table, other),
            vec![(None, &RelationKind::OneToMany)],
            "{table} → {other}"
        );
    }
}

#[test]
fn one_to_one_has_the_same_kind_on_both_sides() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id      Int      @id
          profile Profile?
        }
        model Profile {
          id     Int  @id
          userId Int  @unique
          user   User @relation(fields: [userId], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let one_to_one = RelationKind::OneToOne {
        owner_table: "Profile".to_string(),
    };
    for (table, other) in [("User", "Profile"), ("Profile", "User")] {
        assert_eq!(
            relation_kinds(&schema, table, other),
            vec![(None, &one_to_one)],
            "{table} → {other}"
        );
    }
}

#[test]
fn named_relations_between_the_same_models_keep_their_own_kind() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id          Int     @id
          posts       Post[]  @relation("Written")
          pinnedPost  Post?   @relation("Pinned")
        }
        model Post {
          id       Int   @id
          authorId Int
          pinnerId Int?  @unique
          author   User  @relation("Written", fields: [authorId], references: [id])
          pinner   User? @relation("Pinned",  fields: [pinnerId], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let pinned = RelationKind::OneToOne {
        owner_table: "Post".to_string(),
    };
    for (table, other) in [("User", "Post"), ("Post", "User")] {
        let mut kinds = relation_kinds(&schema, table, other);
        kinds.sort_by_key(|(name, _)| *name);
        assert_eq!(
            kinds,
            vec![
                (Some("Pinned"), &pinned),
                (Some("Written"), &RelationKind::OneToMany)
            ],
            "{table} → {other}"
        );
    }
}

#[test]
fn self_relation_is_one_to_many() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Comment {
          id       Int       @id
          parentId Int?
          parent   Comment?  @relation("Replies", fields: [parentId], references: [id])
          replies  Comment[] @relation("Replies")
        }
    "#;
    let schema = parse_schema(input).unwrap();
    assert_eq!(
        relation_kinds(&schema, "Comment", "Comment"),
        vec![(Some("Replies"), &RelationKind::OneToMany)]
    );
}

#[test]
fn test_prisma_relation_kinds() {
    let schema = parse_schema(include_str!("../../../../../test.prisma")).unwrap();
    let profile = RelationKind::OneToOne {
        owner_table: "Profile".to_string(),
    };
    for table in &schema.tables {
        for r in &table.relations {
            let expected_one_to_one = (r.from_table == "User" && r.to_table == "Profile")
                || (r.from_table == "Profile" && r.to_table == "User");
            match &r.kind {
                RelationKind::ManyToMany { .. } => {}
                kind if expected_one_to_one => assert_eq!(kind, &profile),
                kind => assert_eq!(
                    kind,
                    &RelationKind::OneToMany,
                    "{}: {} → {}",
                    table.name,
                    r.from_table,
                    r.to_table
                ),
            }
        }
    }
}

/// A model whose `@default` holds a value nested in `depth` lists or calls.
fn nested_default_schema(depth: usize, open: &str, close: &str) -> String {
    format!(
        "model A {{\n  id Int @id\n  x  Int @default({}1{})\n}}\n",
        open.repeat(depth),
        close.repeat(depth)
    )
}

#[test]
fn nested_attribute_values_up_to_the_limit_are_accepted() {
    let depth = parser::MAX_ATTR_VALUE_DEPTH;
    for (open, close) in [("[", "]"), ("f(", ")")] {
        let input = nested_default_schema(depth, open, close);
        assert!(
            parse_schema(&input).is_ok(),
            "{depth} levels of `{open}` should be accepted"
        );
    }
}

#[test]
fn nested_attribute_values_above_the_limit_are_a_schema_error() {
    let depth = parser::MAX_ATTR_VALUE_DEPTH + 1;
    for (open, close) in [("[", "]"), ("f(", ")")] {
        let input = nested_default_schema(depth, open, close);
        let err = parse_schema(&input).unwrap_err();
        assert_eq!(err.kind(), crate::importer::ImportErrorKind::Schema);
        assert!(
            err.message().contains("nested too deeply"),
            "unexpected message: {}",
            err.message()
        );
        assert_eq!(err.location().map(|l| l.line), Some(3));
    }
}

// ── Index names and arguments (#234) ────────────────────────────────────────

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

#[test]
fn old_index_json_still_deserializes() {
    use crate::pivot::table::{Index, IndexColumn};
    let json = r#"{"name":"idx","columns":[{"column":"a","sort":"asc","nulls":null}],"unique":false,"partial":null,"indexType":null,"include":[]}"#;
    let idx: Index = serde_json::from_str(json).unwrap();
    assert_eq!(
        idx.columns[0],
        IndexColumn {
            column: "a".to_string(),
            sort: SortDirection::Asc,
            nulls: None,
            length: None,
            ops: None,
        }
    );
    assert!(!idx.clustered);
    // Defaults are not serialized: an unchanged index keeps the same JSON
    assert_eq!(serde_json::to_string(&idx).unwrap(), json);
}

// ── Native types (`@db.*`): the scalar must match the native type (#235) ──

const PG: &str = r#"datasource db { provider = "postgresql" url = env("DATABASE_URL") }"#;
const MYSQL: &str = r#"datasource db { provider = "mysql" url = env("DATABASE_URL") }"#;
const MSSQL: &str = r#"datasource db { provider = "sqlserver" url = env("DATABASE_URL") }"#;
const COCKROACH: &str = r#"datasource db { provider = "cockroachdb" url = env("DATABASE_URL") }"#;

/// Parse one field `x <decl>` in a model under the given datasource and return its type.
fn native(datasource: &str, decl: &str) -> ColumnType {
    let input = format!("{datasource}\nmodel M {{\n  id Int @id\n  x {decl}\n}}\n");
    let schema = parse_schema(&input).unwrap();
    schema.tables[0]
        .columns
        .iter()
        .find(|c| c.name == "x")
        .unwrap()
        .col_type
        .clone()
}

fn ts(precision: u8, with_timezone: bool) -> ScalarType {
    ScalarType::Timestamp {
        precision,
        with_timezone,
    }
}

fn time(precision: u8, with_timezone: bool) -> ScalarType {
    ScalarType::Time {
        precision,
        with_timezone,
    }
}

#[test]
fn native_date() {
    let t = native(PG, "DateTime @db.Date");
    assert_eq!(t.scalar, ScalarType::Date);
    assert_eq!(t.db_hint, Some(DbHint::Date));
}

#[test]
fn native_time_and_timetz() {
    let t = native(PG, "DateTime @db.Time(3)");
    assert_eq!(t.scalar, time(3, false));
    assert_eq!(t.db_hint, Some(DbHint::Time { precision: 3 }));
    let t = native(PG, "DateTime @db.Timetz(2)");
    assert_eq!(t.scalar, time(2, true));
    assert_eq!(t.db_hint, Some(DbHint::Timetz));
    assert_eq!(native(PG, "DateTime @db.Timetz").scalar, time(6, true));
}

#[test]
fn native_timestamp_and_timestamptz() {
    let t = native(PG, "DateTime @db.Timestamp(0)");
    assert_eq!(t.scalar, ts(0, false));
    assert_eq!(t.db_hint, Some(DbHint::Timestamp { precision: 0 }));
    let t = native(PG, "DateTime @db.Timestamptz(3)");
    assert_eq!(t.scalar, ts(3, true));
    assert_eq!(t.db_hint, Some(DbHint::Timestamptz));
    // Omitted precision = database default, not Prisma's bare-DateTime 3
    assert_eq!(native(PG, "DateTime @db.Timestamptz").scalar, ts(6, true));
    assert_eq!(native(MYSQL, "DateTime @db.Timestamp").scalar, ts(0, false));
}

#[test]
fn native_decimal() {
    let t = native(PG, "Decimal @db.Decimal(12, 2)");
    assert_eq!(
        t.scalar,
        ScalarType::Decimal {
            precision: 12,
            scale: 2
        }
    );
    assert_eq!(
        t.db_hint,
        Some(DbHint::Numeric {
            precision: 12,
            scale: 2
        })
    );
    let t = native(PG, "Decimal @db.Numeric(precision: 10, scale: 4)");
    assert_eq!(
        t.scalar,
        ScalarType::Decimal {
            precision: 10,
            scale: 4
        }
    );
}

#[test]
fn native_jsonb_is_a_scalar_not_a_custom_hint() {
    let t = native(PG, "Json @db.JsonB");
    assert_eq!(t.scalar, ScalarType::JsonB);
    assert_eq!(t.db_hint, None);
    let t = native(PG, "Json @db.Json");
    assert_eq!(t.scalar, ScalarType::Json);
    assert_eq!(t.db_hint, None);
}

#[test]
fn native_scalars_the_pivot_already_has() {
    assert_eq!(native(PG, "Int @db.SmallInt").scalar, ScalarType::SmallInt);
    assert_eq!(native(PG, "Float @db.Real").scalar, ScalarType::Float);
    assert_eq!(native(PG, "String @db.Uuid").scalar, ScalarType::Uuid);
    assert_eq!(native(PG, "String @db.Inet").scalar, ScalarType::Inet);
    assert_eq!(native(PG, "String @db.Xml").scalar, ScalarType::Xml);
    assert_eq!(
        native(PG, "String @db.Citext").db_hint,
        Some(DbHint::Citext)
    );
}

#[test]
fn bare_types_keep_prisma_defaults() {
    let t = native(PG, "DateTime");
    assert_eq!(t.scalar, ts(3, false));
    assert_eq!(t.db_hint, None);
    assert_eq!(
        native(PG, "Decimal").scalar,
        ScalarType::Decimal {
            precision: 65,
            scale: 30
        }
    );
    // Native type on a base it does not refine: scalar untouched
    assert_eq!(native(PG, "String @db.Text").scalar, ScalarType::String);
}

#[test]
fn native_mysql_unsigned_and_datetime() {
    let t = native(MYSQL, "Int @db.UnsignedInt");
    assert_eq!(t.scalar, ScalarType::Int);
    assert_eq!(t.db_hint, Some(DbHint::Int { unsigned: true }));
    assert_eq!(
        native(MYSQL, "BigInt @db.UnsignedBigInt").db_hint,
        Some(DbHint::BigInt { unsigned: true })
    );
    assert_eq!(
        native(MYSQL, "Int @db.UnsignedTinyInt").db_hint,
        Some(DbHint::TinyInt { unsigned: true })
    );
    assert_eq!(
        native(MYSQL, "Int @db.MediumInt").db_hint,
        Some(DbHint::MediumInt { unsigned: false })
    );
    let t = native(MYSQL, "DateTime @db.DateTime(3)");
    assert_eq!(t.scalar, ScalarType::DateTime { precision: 3 });
    assert_eq!(t.db_hint, Some(DbHint::DateTime { precision: 3 }));
    assert_eq!(
        native(MYSQL, "Float @db.Double").db_hint,
        Some(DbHint::DoublePrecision)
    );
}

#[test]
fn native_sqlserver_types() {
    let t = native(MSSQL, "String @db.NVarChar(Max)");
    assert_eq!(t.db_hint, Some(DbHint::NVarChar { length: None }));
    assert_eq!(
        native(MSSQL, "String @db.VarChar(Max)").db_hint,
        Some(DbHint::VarChar { length: None })
    );
    assert_eq!(
        native(MSSQL, "String @db.NChar(10)").db_hint,
        Some(DbHint::NChar { length: 10 })
    );
    let t = native(MSSQL, "DateTime @db.DateTimeOffset");
    assert_eq!(t.scalar, ts(7, true));
    assert_eq!(t.db_hint, Some(DbHint::DateTimeOffset { precision: 7 }));
    let t = native(MSSQL, "DateTime @db.DateTime2(2)");
    assert_eq!(t.scalar, ScalarType::DateTime { precision: 2 });
    assert_eq!(
        native(MSSQL, "DateTime @db.DateTime").scalar,
        ScalarType::DateTime { precision: 3 }
    );
    let t = native(MSSQL, "String @db.UniqueIdentifier");
    assert_eq!(t.scalar, ScalarType::Uuid);
    assert_eq!(t.db_hint, Some(DbHint::UniqueIdentifier));
    assert_eq!(
        native(MSSQL, "Float @db.Float(53)").db_hint,
        Some(DbHint::Float {
            precision: Some(53)
        })
    );
    assert_eq!(
        native(MSSQL, "Decimal @db.SmallMoney").db_hint,
        Some(DbHint::SmallMoney)
    );
    assert_eq!(
        native(MSSQL, "Bytes @db.Image").db_hint,
        Some(DbHint::Image)
    );
}

#[test]
fn native_cockroach_aliases() {
    assert_eq!(
        native(COCKROACH, "String @db.String(40)").db_hint,
        Some(DbHint::VarChar { length: Some(40) })
    );
    let t = native(COCKROACH, "Int @db.Int2");
    assert_eq!(t.scalar, ScalarType::SmallInt);
    assert_eq!(t.db_hint, Some(DbHint::SmallInt { unsigned: false }));
    assert_eq!(
        native(COCKROACH, "BigInt @db.Int8").db_hint,
        Some(DbHint::BigInt { unsigned: false })
    );
    assert_eq!(
        native(COCKROACH, "Float @db.Float4").scalar,
        ScalarType::Float
    );
    assert_eq!(
        native(COCKROACH, "Bytes @db.Bytes").db_hint,
        Some(DbHint::ByteA)
    );
    assert_eq!(
        native(COCKROACH, "String @db.CatalogSingleChar").db_hint,
        Some(DbHint::SingleChar)
    );
}

#[test]
fn old_pivot_json_still_deserializes() {
    let old: Vec<DbHint> = serde_json::from_str(
        r#"[{"kind":"int"},{"kind":"varChar","length":255},{"kind":"float"}]"#,
    )
    .unwrap();
    assert_eq!(
        old,
        vec![
            DbHint::Int { unsigned: false },
            DbHint::VarChar { length: Some(255) },
            DbHint::Float { precision: None },
        ]
    );
    let t: ScalarType = serde_json::from_str(r#"{"kind":"time","precision":3}"#).unwrap();
    assert_eq!(t, time(3, false));
    // Defaults are not serialized: unchanged columns keep the same JSON
    assert_eq!(
        serde_json::to_string(&DbHint::Int { unsigned: false }).unwrap(),
        r#"{"kind":"int"}"#
    );
    assert_eq!(
        serde_json::to_string(&time(3, false)).unwrap(),
        r#"{"kind":"time","precision":3}"#
    );
}

#[test]
fn enum_variant_fields_are_camel_case_and_read_1_0_0_keys() {
    let json = serde_json::to_string(&ScalarType::Timestamp {
        precision: 3,
        with_timezone: true,
    })
    .unwrap();
    assert!(json.contains("\"withTimezone\""), "{json}");
    assert!(!json.contains("with_timezone"), "{json}");
    // Pivot 1.0.0 wrote these keys in snake_case
    let old: ScalarType =
        serde_json::from_str(r#"{"kind":"timestamp","precision":3,"with_timezone":true}"#).unwrap();
    assert_eq!(old, ts(3, true));
    let old: DbHint = serde_json::from_str(r#"{"kind":"custom","type_expr":"Foo"}"#).unwrap();
    assert_eq!(
        old,
        DbHint::Custom {
            type_expr: "Foo".to_string()
        }
    );
    let old: RelationKind =
        serde_json::from_str(r#"{"kind":"oneToOne","owner_table":"User"}"#).unwrap();
    assert_eq!(
        old,
        RelationKind::OneToOne {
            owner_table: "User".to_string()
        }
    );
}

/// Implicit many-to-many relations of `table`, as `(name, junction, other table)`.
fn m2m_of(schema: &crate::pivot::Schema, table: &str) -> Vec<(Option<String>, String, String)> {
    schema
        .tables
        .iter()
        .find(|t| t.name == table)
        .unwrap()
        .relations
        .iter()
        .filter_map(|r| match &r.kind {
            RelationKind::ManyToMany { junction, implicit } => {
                assert!(implicit);
                Some((r.name.clone(), junction.table.clone(), r.to_table.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn named_implicit_many_to_many_is_kept() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id    Int    @id
          posts Post[]
          liked Post[] @relation("Likes")
        }
        model Post {
          id       Int    @id
          authorId Int
          author   User   @relation(fields: [authorId], references: [id])
          likers   User[] @relation("Likes")
        }
        "#,
    )
    .unwrap();
    let expected = (Some("Likes".to_string()), "_Likes".to_string());
    let user = m2m_of(&schema, "User");
    assert_eq!(user.len(), 1);
    assert_eq!((user[0].0.clone(), user[0].1.clone()), expected);
    assert_eq!(user[0].2, "Post");
    let post = m2m_of(&schema, "Post");
    assert_eq!(post.len(), 1);
    assert_eq!((post[0].0.clone(), post[0].1.clone()), expected);
    assert_eq!(post[0].2, "User");
    // The one-to-many is still there, on both sides.
    for t in ["User", "Post"] {
        let table = schema.tables.iter().find(|x| x.name == t).unwrap();
        assert!(table
            .relations
            .iter()
            .any(|r| matches!(r.kind, RelationKind::OneToMany)));
    }
}

#[test]
fn unnamed_implicit_many_to_many_keeps_default_junction_name() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(
        m2m_of(&schema, "Post"),
        [(None, "_PostToTag".to_string(), "Tag".to_string())]
    );
    assert_eq!(m2m_of(&schema, "Tag").len(), 1);
}

#[test]
fn self_implicit_many_to_many_is_kept_once() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id         Int    @id
          followedBy User[] @relation("UserFollows")
          following  User[] @relation("UserFollows")
        }
        "#,
    )
    .unwrap();
    assert_eq!(
        m2m_of(&schema, "User"),
        [(
            Some("UserFollows".to_string()),
            "_UserFollows".to_string(),
            "User".to_string()
        )]
    );
}

#[test]
fn list_fields_with_different_relation_names_are_not_many_to_many() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model A {
          id Int @id
          bs B[] @relation("X")
        }
        model B {
          id Int @id
          as A[] @relation("Y")
        }
        "#,
    )
    .unwrap();
    assert!(m2m_of(&schema, "A").is_empty());
    assert!(m2m_of(&schema, "B").is_empty());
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

#[test]
fn prisma_index_args_fixture() {
    let schema = parse_schema(include_str!("fixtures/index_args.prisma")).unwrap();
    let product = schema.tables.iter().find(|t| t.name == "Product").unwrap();
    let price = product.columns.iter().find(|c| c.name == "price").unwrap();
    assert_eq!(
        price.col_type.scalar,
        ScalarType::Decimal {
            precision: 12,
            scale: 2,
        }
    );
    assert_eq!(
        price.col_type.db_hint,
        Some(DbHint::Numeric {
            precision: 12,
            scale: 2,
        })
    );
    let default_price = product
        .columns
        .iter()
        .find(|c| c.name == "defaultPrice")
        .unwrap();
    assert_eq!(
        default_price.col_type.scalar,
        ScalarType::Decimal {
            precision: 65,
            scale: 30,
        }
    );

    let index = &product.indexes[0];
    assert_eq!(index.columns[0].column, "name");
    assert_eq!(index.columns[0].sort, SortDirection::Desc);
    assert_eq!(index.columns[0].length, Some(10));
    assert_eq!(index.columns[1].column, "sku");
    assert_eq!(index.columns[1].sort, SortDirection::Asc);
    assert_eq!(index.columns[1].length, None);

    let pk = product.primary_key.as_ref().unwrap();
    assert_eq!(pk.columns, ["id"]);
    assert_eq!(pk.column_options[0].column, "id");
    assert_eq!(pk.column_options[0].length, Some(10));
    assert_eq!(pk.column_options[0].sort, SortDirection::Asc);

    let unique = product
        .unique_constraints
        .iter()
        .find(|u| u.columns == ["name", "sku"])
        .unwrap();
    assert_eq!(unique.column_options[0].column, "name");
    assert_eq!(unique.column_options[0].length, Some(20));
    assert_eq!(unique.column_options[0].sort, SortDirection::Asc);
    assert_eq!(unique.column_options[1].column, "sku");
    assert_eq!(unique.column_options[1].sort, SortDirection::Desc);
    assert_eq!(unique.column_options[1].length, None);

    let field_unique = product
        .unique_constraints
        .iter()
        .find(|u| u.columns == ["code"])
        .unwrap();
    assert_eq!(field_unique.column_options[0].length, Some(6));
    assert_eq!(field_unique.column_options[0].sort, SortDirection::Desc);

    let composite = schema
        .tables
        .iter()
        .find(|t| t.name == "Composite")
        .unwrap();
    let pk = composite.primary_key.as_ref().unwrap();
    assert_eq!(pk.columns, ["first", "second"]);
    assert_eq!(pk.column_options[0].column, "first");
    assert_eq!(pk.column_options[0].length, Some(10));
    assert_eq!(pk.column_options[1].column, "second");
    assert_eq!(pk.column_options[1].length, Some(12));
    assert_eq!(pk.column_options[1].sort, SortDirection::Desc);

    let plain = schema.tables.iter().find(|t| t.name == "Plain").unwrap();
    assert!(plain
        .primary_key
        .as_ref()
        .unwrap()
        .column_options
        .is_empty());
    assert!(plain.unique_constraints[0].column_options.is_empty());
    assert_eq!(plain.indexes[0].columns[0].length, None);
    assert_eq!(plain.indexes[0].columns[0].sort, SortDirection::Asc);

    let json = schema.to_canonical_json().unwrap();
    assert_eq!(Schema::from_json(&json).unwrap(), schema);
}

#[test]
fn prisma_index_args_decimal_large_precision() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Payment {
          id Int @id
          amount Decimal @db.Decimal(1000, 256)
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let amount = &schema.tables[0].columns[1];
    assert_eq!(
        amount.col_type.scalar,
        ScalarType::Decimal {
            precision: 1000,
            scale: 256,
        }
    );
    assert_eq!(
        amount.col_type.db_hint,
        Some(DbHint::Numeric {
            precision: 1000,
            scale: 256,
        })
    );
}

#[test]
fn prisma_index_args_legacy_json() {
    use crate::pivot::table::{IndexColumn, PrimaryKey, UniqueConstraint};

    let key_json = serde_json::json!({"name": null, "columns": ["id"]});
    let key: PrimaryKey = serde_json::from_value(key_json.clone()).unwrap();
    assert!(key.column_options.is_empty());
    assert_eq!(serde_json::to_value(key).unwrap(), key_json);
    let unique: UniqueConstraint = serde_json::from_value(key_json.clone()).unwrap();
    assert!(unique.column_options.is_empty());
    assert_eq!(serde_json::to_value(unique).unwrap(), key_json);

    let index_json = serde_json::json!({"column": "id", "sort": "asc", "nulls": null});
    let column: IndexColumn = serde_json::from_value(index_json.clone()).unwrap();
    assert_eq!(column.length, None);
    assert_eq!(serde_json::to_value(column).unwrap(), index_json);
}

#[test]
fn prisma_index_args_invalid_values() {
    for annotation in [
        "@id(length: -1)",
        "@id(length: 0)",
        "@id(length: 4294967296)",
        "@id(sort: Invalid)",
    ] {
        let input = format!("model A {{ id String {annotation} }}");
        let error = parse_schema(&input).unwrap_err();
        assert_eq!(error.kind(), crate::importer::ImportErrorKind::Schema);
    }
    let error = parse_schema("model A { id Int @id x Decimal @db.Decimal(-1, 2) }").unwrap_err();
    assert_eq!(error.kind(), crate::importer::ImportErrorKind::Schema);
}
