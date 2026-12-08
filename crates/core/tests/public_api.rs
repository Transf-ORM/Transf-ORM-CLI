use transf_orm_core::api::{self, DatabaseKind, Pivot};

const PRISMA_SCHEMA: &str = r#"
    datasource db {
        provider = "postgresql"
        url = env("DATABASE_URL")
    }

    model User {
        id Int @id
    }
"#;

#[test]
fn public_facade_builds_and_converts_a_pivot() {
    let pivot = Pivot::new(DatabaseKind::PostgreSql);
    let serialized = api::export(&pivot, "pivot").expect("pivot serialization failed");
    let restored = Pivot::from_json(&serialized).expect("pivot deserialization failed");
    assert_eq!(restored, pivot);

    let parsed = api::import(PRISMA_SCHEMA, "prisma").expect("Prisma import failed");
    assert_eq!(parsed.tables[0].name, "User");

    let converted =
        api::transform(PRISMA_SCHEMA, "prisma", "pivot").expect("Prisma-to-pivot transform failed");
    let expected = api::export(&parsed, "pivot").expect("pivot export failed");
    assert_eq!(converted.content, expected);
}

#[test]
fn public_facade_exposes_ir_types_and_orm_lookup() {
    let orm = api::find("PRISMA").expect("Prisma should be registered");
    assert_eq!(orm.name, "prisma");
    assert_eq!(orm.display_name, "Prisma");
    assert!(api::find("unknown").is_none());

    let _: Option<api::Schema> = None;
    let _: Option<api::Table> = None;
    let _: Option<api::Column> = None;
    let _: Option<api::Enum> = None;
    let _: Option<api::View> = None;
    let _: Option<api::Index> = None;
    let _: Option<api::ForeignKey> = None;
    let _: Option<api::OrmKind> = None;
    let _: Option<api::OrmMetadata> = None;
}

#[test]
fn public_facade_detects_schemas_in_a_directory() {
    let dir = std::env::temp_dir().join(format!("transf-orm-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("prisma")).unwrap();
    std::fs::write(dir.join("prisma").join("schema.prisma"), "").unwrap();

    let found = api::detect_in_dir(&dir);
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].orm.name, "prisma");
    assert_eq!(
        found[0].path,
        std::path::Path::new("prisma").join("schema.prisma")
    );
}
