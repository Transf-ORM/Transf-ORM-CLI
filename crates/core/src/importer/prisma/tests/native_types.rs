//! Native types (`@db.*`): the scalar must match the native type.

use super::*;
use crate::pivot::types::{ColumnType, DbHint, ScalarType};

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
