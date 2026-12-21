use super::ast::{RawArg, RawAttr, RawModel, RawValue};
use crate::pivot::relation::ReferentialAction;
use crate::pivot::table::{IndexColumn, IndexType, SortDirection};
use crate::pivot::types::{DbHint, DefaultFn, DefaultValue, LiteralValue, ScalarType};
use crate::pivot::DatabaseKind;

// ── Duplication helpers ────────────────────────────────────────────────────

/// Extracts `db_name` (from `@@map`) and `db_schema` (from `@@schema`) from a raw model's
/// block attributes.
pub(super) fn extract_db_naming(raw: &RawModel) -> (Option<String>, Option<String>) {
    let db_name = raw
        .block_attr("map")
        .and_then(|a| a.positional(0))
        .and_then(|v| v.as_str().map(String::from));
    let db_schema = raw
        .block_attr("schema")
        .and_then(|a| a.positional(0))
        .and_then(|v| v.as_str().map(String::from));
    (db_name, db_schema)
}

/// Extracts a column list from `named("fields")` or `positional(0)`.
///
/// Used for `@@unique`, `@@id` and similar multi-column attributes. A column
/// written with arguments (`a(sort: Desc)`, `title(length: 10)`) is parsed as a
/// call: its name is kept, so the column is never dropped.
pub(super) fn extract_columns_from_attr(attr: &RawAttr) -> Vec<String> {
    match attr.named("fields").or_else(|| attr.positional(0)) {
        Some(RawValue::Array(items)) => items.iter().filter_map(column_name).collect(),
        Some(other) => column_name(other).into_iter().collect(),
        None => Vec::new(),
    }
}

/// Column name of one item of a column list: `a`, `"a"` or `a(...)`.
fn column_name(v: &RawValue) -> Option<String> {
    match v {
        RawValue::Call(name, _) => Some(name.clone()),
        other => other
            .as_ident()
            .or_else(|| other.as_str())
            .map(String::from),
    }
}

// ── Index helpers ──────────────────────────────────────────────────────────

/// Parse an index column descriptor from a Prisma attribute value.
///
/// Handles both a plain identifier (`email`) and a function-call form
/// (`email(sort: Desc, length: 10, ops: JsonbPathOps)`) produced by
/// `@@index([email(sort: Desc)])`.
pub(super) fn extract_one_index_col(v: &RawValue) -> IndexColumn {
    let plain = |column: &str| IndexColumn {
        column: column.to_string(),
        sort: SortDirection::Asc,
        nulls: None,
        length: None,
        ops: None,
    };
    match v {
        RawValue::Ident(name) => plain(name),
        RawValue::Call(name, args) => {
            let named = |key: &str| {
                args.iter().find_map(|a| match a {
                    RawArg::Named(k, v) if k == key => Some(v),
                    _ => None,
                })
            };
            let sort = match named("sort").and_then(RawValue::as_ident) {
                Some("Desc") => SortDirection::Desc,
                _ => SortDirection::Asc,
            };
            IndexColumn {
                sort,
                length: named("length").and_then(RawValue::as_int).map(|n| n as u32),
                ops: named("ops").and_then(map_index_ops),
                ..plain(name)
            }
        }
        _ => plain(""),
    }
}

/// SQL operator class of a Prisma `ops:` argument.
///
/// `raw("gin_trgm_ops")` is kept verbatim. A Prisma identifier is converted to its
/// SQL name: `JsonbPathOps` → `jsonb_path_ops`, `Int4MinMaxMultiOps` →
/// `int4_minmax_multi_ops` (digits stay attached, `MinMax` is one word in SQL).
pub(super) fn map_index_ops(v: &RawValue) -> Option<String> {
    match v {
        RawValue::Ident(id) => {
            let mut sql = String::new();
            for (i, c) in id.chars().enumerate() {
                if c.is_ascii_uppercase() {
                    if i > 0 {
                        sql.push('_');
                    }
                    sql.push(c.to_ascii_lowercase());
                } else {
                    sql.push(c);
                }
            }
            Some(sql.replace("min_max", "minmax"))
        }
        RawValue::Call(name, args) if name == "raw" => args.iter().find_map(|a| match a {
            RawArg::Positional(v) => v.as_str().map(String::from),
            _ => None,
        }),
        RawValue::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// SQL name of an `@@index` / `@@fulltext`: `map:` (Prisma 3+), falling back to
/// `name:` used by older schemas.
pub(super) fn index_name(attr: &RawAttr) -> Option<String> {
    attr.named("map")
        .or_else(|| attr.named("name"))
        .and_then(|v| v.as_str().map(String::from))
}

/// `clustered: true` on an index attribute (SQL Server).
pub(super) fn index_clustered(attr: &RawAttr) -> bool {
    attr.named("clustered").and_then(RawValue::as_ident) == Some("true")
}

pub(super) fn extract_index_columns(v: &RawValue) -> Vec<IndexColumn> {
    match v {
        RawValue::Array(items) => items.iter().map(extract_one_index_col).collect(),
        other => vec![extract_one_index_col(other)],
    }
}

pub(super) fn map_index_type(s: &str) -> IndexType {
    match s {
        "BTree" | "Btree" => IndexType::BTree,
        "Hash" => IndexType::Hash,
        "Gin" => IndexType::Gin,
        "Gist" => IndexType::Gist,
        "Brin" => IndexType::Brin,
        "SpGist" => IndexType::SpGist,
        other => IndexType::Custom {
            name: other.to_string(),
        },
    }
}

// ── Type mapping helpers ───────────────────────────────────────────────────

pub(super) fn map_scalar_type(prisma_type: &str) -> Option<ScalarType> {
    Some(match prisma_type {
        "String" => ScalarType::String,
        "Int" => ScalarType::Int,
        "BigInt" => ScalarType::BigInt,
        // Prisma Float is 64-bit (equivalent to Double in our IR)
        "Float" => ScalarType::Double,
        "Decimal" => ScalarType::Decimal {
            precision: 65,
            scale: 30,
        },
        "Boolean" => ScalarType::Boolean,
        "DateTime" => ScalarType::Timestamp {
            precision: 3,
            with_timezone: false,
        },
        "Json" => ScalarType::Json,
        "Bytes" => ScalarType::Bytes,
        _ => return None,
    })
}

// ── Native type (`@db.*`) helpers ─────────────────────────────────────────

/// First integer argument, positional or named (e.g. `@db.VarChar(255)`).
fn first_int(args: &[RawArg]) -> Option<i64> {
    args.iter().find_map(|a| match a {
        RawArg::Positional(v) | RawArg::Named(_, v) => v.as_int(),
    })
}

/// Length argument that may be the `Max` keyword (SQL Server `VARCHAR(MAX)`).
///
/// Returns `Some(None)` for `Max`, `Some(Some(n))` for a number and `None` when
/// the argument is missing.
fn length_or_max(args: &[RawArg]) -> Option<Option<u32>> {
    args.iter().find_map(|a| match a {
        RawArg::Positional(v) | RawArg::Named(_, v) => match v.as_ident() {
            Some(id) if id.eq_ignore_ascii_case("max") => Some(None),
            _ => v.as_int().map(|n| Some(n as u32)),
        },
    })
}

/// `(precision, scale)` from positional args, with `precision:` / `scale:` named fallback.
fn precision_scale(args: &[RawArg]) -> (Option<u8>, Option<u8>) {
    let named = |key: &str| {
        args.iter().find_map(|a| match a {
            RawArg::Named(k, v) if k == key => v.as_int().map(|n| n as u8),
            _ => None,
        })
    };
    let mut pos = args.iter().filter_map(|a| match a {
        RawArg::Positional(v) => v.as_int().map(|n| n as u8),
        _ => None,
    });
    let p = named("precision").or_else(|| pos.next());
    let s = named("scale").or_else(|| pos.next());
    (p, s)
}

/// Fractional-seconds precision of a time type, or the database default when omitted.
///
/// `@db.Timestamp` without an argument emits `TIMESTAMP`, whose precision is the
/// engine's default: 0 on MySQL/MariaDB, 7 on SQL Server, 6 elsewhere (PostgreSQL,
/// CockroachDB).
fn time_precision(args: &[RawArg], database: &DatabaseKind) -> u8 {
    first_int(args).map(|n| n as u8).unwrap_or(match database {
        DatabaseKind::MySql | DatabaseKind::MariaDb => 0,
        DatabaseKind::MsSql => 7,
        _ => 6,
    })
}

/// Map a Prisma native type attribute (`@db.VarChar(255)`) to a [`DbHint`].
///
/// Returns `None` when the attribute is not a `@db.*` one, when a required
/// argument is missing, or when the native type adds nothing the scalar does not
/// already say (`@db.Json`, `@db.JsonB`, `@db.Boolean`). Native types with no
/// pivot equivalent (e.g. MongoDB `@db.ObjectId`) fall back to [`DbHint::Custom`].
pub(super) fn map_db_hint(path: &str, args: &[RawArg], database: &DatabaseKind) -> Option<DbHint> {
    let hint = path.strip_prefix("db.")?;
    let precision = || time_precision(args, database);

    Some(match hint {
        // ── String ───────────────────────────────────────────────────────
        "VarChar" | "String" => DbHint::VarChar {
            length: length_or_max(args)?,
        },
        "Char" => DbHint::Char {
            length: first_int(args)? as u32,
        },
        "NVarChar" => DbHint::NVarChar {
            length: length_or_max(args)?,
        },
        "NChar" => DbHint::NChar {
            length: first_int(args)? as u32,
        },
        "Text" => DbHint::Text,
        "TinyText" => DbHint::TinyText,
        "MediumText" => DbHint::MediumText,
        "LongText" => DbHint::LongText,
        "NText" => DbHint::NText,
        "Citext" => DbHint::Citext,
        "CatalogSingleChar" => DbHint::SingleChar,
        // ── Integer ──────────────────────────────────────────────────────
        "TinyInt" => DbHint::TinyInt { unsigned: false },
        "UnsignedTinyInt" => DbHint::TinyInt { unsigned: true },
        "SmallInt" | "Int2" => DbHint::SmallInt { unsigned: false },
        "UnsignedSmallInt" => DbHint::SmallInt { unsigned: true },
        "MediumInt" => DbHint::MediumInt { unsigned: false },
        "UnsignedMediumInt" => DbHint::MediumInt { unsigned: true },
        "Int" | "Integer" | "Int4" => DbHint::Int { unsigned: false },
        "UnsignedInt" => DbHint::Int { unsigned: true },
        "BigInt" | "Int8" => DbHint::BigInt { unsigned: false },
        "UnsignedBigInt" => DbHint::BigInt { unsigned: true },
        "Year" => DbHint::Year,
        // ── Float / decimal ──────────────────────────────────────────────
        "Float" => DbHint::Float {
            precision: first_int(args).map(|n| n as u8),
        },
        "DoublePrecision" | "Double" | "Float8" => DbHint::DoublePrecision,
        "Real" | "Float4" => DbHint::Real,
        "Decimal" | "Numeric" => {
            let (p, s) = precision_scale(args);
            DbHint::Numeric {
                precision: p?,
                scale: s?,
            }
        }
        "Money" => DbHint::Money,
        "SmallMoney" => DbHint::SmallMoney,
        // ── Binary / blob ─────────────────────────────────────────────────
        "VarBinary" => DbHint::VarBinary {
            length: length_or_max(args)?,
        },
        "Binary" => DbHint::Binary {
            length: first_int(args)? as u32,
        },
        "TinyBlob" => DbHint::TinyBlob,
        "Blob" => DbHint::Blob,
        "MediumBlob" => DbHint::MediumBlob,
        "LongBlob" => DbHint::LongBlob,
        "Image" => DbHint::Image,
        "ByteA" | "Bytes" => DbHint::ByteA,
        "Bit" | "VarBit" => DbHint::Bit {
            length: first_int(args).map(|n| n as u32),
        },
        // ── Date / time ──────────────────────────────────────────────────
        "Date" => DbHint::Date,
        "Time" => DbHint::Time {
            precision: precision(),
        },
        "Timetz" => DbHint::Timetz,
        "DateTime" => DbHint::DateTime {
            precision: datetime_precision(args, database),
        },
        "DateTime2" => DbHint::DateTime2 {
            precision: precision(),
        },
        "SmallDateTime" => DbHint::SmallDateTime,
        "DateTimeOffset" => DbHint::DateTimeOffset {
            precision: precision(),
        },
        "Timestamp" => DbHint::Timestamp {
            precision: precision(),
        },
        "Timestamptz" => DbHint::Timestamptz,
        "Interval" => DbHint::Interval,
        // ── Types the scalar already describes fully ──────────────────────
        "Json" | "JsonB" | "Boolean" => return None,
        // ── Identifiers / network / misc ──────────────────────────────────
        "Uuid" => DbHint::Uuid,
        "UniqueIdentifier" => DbHint::UniqueIdentifier,
        "Inet" => DbHint::Inet,
        "Cidr" => DbHint::Cidr,
        "Xml" => DbHint::Xml,
        "Oid" => DbHint::Oid,
        other => DbHint::Custom {
            type_expr: other.to_string(),
        },
    })
}

/// Precision of `@db.DateTime`: SQL Server's legacy `DATETIME` is fixed at
/// 1/300 s (stored as 3); MySQL `DATETIME(n)` follows [`time_precision`].
fn datetime_precision(args: &[RawArg], database: &DatabaseKind) -> u8 {
    match database {
        DatabaseKind::MsSql => 3,
        _ => time_precision(args, database),
    }
}

/// Refine the scalar derived from the Prisma base type with its `@db.*` attribute.
///
/// The pivot's scalar must never contradict the native type: `DateTime @db.Date`
/// is a `Date`, `Decimal @db.Decimal(12, 2)` a `Decimal { 12, 2 }`, `Json @db.JsonB`
/// a `JsonB`. Only combinations Prisma accepts for that base type are refined;
/// anything else returns `base` unchanged.
pub(super) fn refine_scalar(
    base: ScalarType,
    path: &str,
    args: &[RawArg],
    database: &DatabaseKind,
) -> ScalarType {
    let Some(native) = path.strip_prefix("db.") else {
        return base;
    };
    let precision = || time_precision(args, database);
    match (&base, native) {
        (ScalarType::Timestamp { .. }, "Date") => ScalarType::Date,
        (ScalarType::Timestamp { .. }, "Time") => ScalarType::Time {
            precision: precision(),
            with_timezone: false,
        },
        (ScalarType::Timestamp { .. }, "Timetz") => ScalarType::Time {
            precision: precision(),
            with_timezone: true,
        },
        (ScalarType::Timestamp { .. }, "Timestamp") => ScalarType::Timestamp {
            precision: precision(),
            with_timezone: false,
        },
        (ScalarType::Timestamp { .. }, "Timestamptz" | "DateTimeOffset") => ScalarType::Timestamp {
            precision: precision(),
            with_timezone: true,
        },
        (ScalarType::Timestamp { .. }, "DateTime") => ScalarType::DateTime {
            precision: datetime_precision(args, database),
        },
        (ScalarType::Timestamp { .. }, "DateTime2") => ScalarType::DateTime {
            precision: precision(),
        },
        (ScalarType::Timestamp { .. }, "SmallDateTime") => ScalarType::DateTime { precision: 0 },
        (ScalarType::Decimal { .. }, "Decimal" | "Numeric") => match precision_scale(args) {
            (Some(precision), Some(scale)) => ScalarType::Decimal { precision, scale },
            _ => base,
        },
        (ScalarType::Json, "JsonB") => ScalarType::JsonB,
        (ScalarType::Int, "SmallInt" | "Int2") => ScalarType::SmallInt,
        (ScalarType::Double, "Real" | "Float4") => ScalarType::Float,
        (ScalarType::String, "Uuid" | "UniqueIdentifier") => ScalarType::Uuid,
        (ScalarType::String, "Inet") => ScalarType::Inet,
        (ScalarType::String, "Cidr") => ScalarType::Cidr,
        (ScalarType::String, "Xml") => ScalarType::Xml,
        _ => base,
    }
}

/// Map the value of a `@default(...)` attribute.
///
/// A function the pivot does not model, or a known one with unexpected arguments,
/// is kept as [`DefaultFn::Custom`] with its arguments. Returns `None` only for a
/// value with no pivot equivalent (a function call inside a list): the caller must
/// then record it as an unknown feature.
pub(super) fn map_default_value(v: &RawValue) -> Option<DefaultValue> {
    let RawValue::Call(name, args) = v else {
        return map_literal(v).map(DefaultValue::Literal);
    };
    let function = match (name.as_str(), args.as_slice()) {
        ("autoincrement", []) => DefaultFn::AutoIncrement,
        ("now", []) => DefaultFn::Now,
        // Prisma's `uuid()` is a version 4 and `cuid()` a version 1
        ("uuid", [] | [RawArg::Positional(RawValue::Int(4))]) => DefaultFn::Uuid,
        ("uuid", [RawArg::Positional(RawValue::Int(7))]) => DefaultFn::UuidV7,
        ("cuid", [] | [RawArg::Positional(RawValue::Int(1))]) => DefaultFn::Cuid,
        ("cuid", [RawArg::Positional(RawValue::Int(2))]) | ("cuid2", []) => DefaultFn::Cuid2,
        ("ulid", []) => DefaultFn::Ulid,
        ("dbgenerated", []) => return Some(DefaultValue::DbGenerated),
        ("dbgenerated", [RawArg::Positional(RawValue::Str(expr))]) => {
            return Some(DefaultValue::Raw(expr.clone()))
        }
        _ => DefaultFn::Custom {
            expr: raw_value_to_psl(v),
        },
    };
    Some(DefaultValue::Function(function))
}

/// Map a literal default, or `None` if it is or contains a function call.
fn map_literal(v: &RawValue) -> Option<LiteralValue> {
    Some(match v {
        RawValue::Str(s) => LiteralValue::String(s.clone()),
        RawValue::Int(n) => LiteralValue::Int(*n),
        RawValue::Float(f) => LiteralValue::Float(*f),
        RawValue::Ident(s) => match s.as_str() {
            "true" => LiteralValue::Bool(true),
            "false" => LiteralValue::Bool(false),
            other => LiteralValue::String(other.to_string()),
        },
        RawValue::Array(items) => {
            LiteralValue::List(items.iter().map(map_literal).collect::<Option<_>>()?)
        }
        RawValue::Call(..) => return None,
    })
}

/// Write a value back in Prisma syntax (`sequence(start: 5)`).
fn raw_value_to_psl(v: &RawValue) -> String {
    match v {
        // JSON escapes are the ones Prisma strings use
        RawValue::Str(s) => serde_json::Value::String(s.clone()).to_string(),
        RawValue::Int(n) => n.to_string(),
        RawValue::Float(f) => format!("{f:?}"),
        RawValue::Ident(s) => s.clone(),
        RawValue::Array(items) => {
            let items: Vec<_> = items.iter().map(raw_value_to_psl).collect();
            format!("[{}]", items.join(", "))
        }
        RawValue::Call(name, args) => {
            let args: Vec<_> = args
                .iter()
                .map(|a| match a {
                    RawArg::Named(k, v) => format!("{k}: {}", raw_value_to_psl(v)),
                    RawArg::Positional(v) => raw_value_to_psl(v),
                })
                .collect();
            format!("{name}({})", args.join(", "))
        }
    }
}

pub(super) fn parse_referential_action(s: &str) -> Option<ReferentialAction> {
    Some(match s {
        "Cascade" => ReferentialAction::Cascade,
        "Restrict" => ReferentialAction::Restrict,
        "SetNull" => ReferentialAction::SetNull,
        "SetDefault" => ReferentialAction::SetDefault,
        "NoAction" => ReferentialAction::NoAction,
        _ => return None,
    })
}

// ── Unknown attribute helpers ──────────────────────────────────────────────

pub(super) fn raw_value_to_json(v: &RawValue) -> serde_json::Value {
    match v {
        RawValue::Str(s) => serde_json::Value::String(s.clone()),
        RawValue::Int(n) => serde_json::json!(n),
        RawValue::Float(f) => serde_json::json!(f),
        RawValue::Ident(s) => serde_json::Value::String(s.clone()),
        RawValue::Array(items) => {
            serde_json::Value::Array(items.iter().map(raw_value_to_json).collect())
        }
        RawValue::Call(name, args) => serde_json::json!({
            "fn": name,
            "args": args.iter().map(|a| match a {
                RawArg::Named(k, v)   => serde_json::json!({ k: raw_value_to_json(v) }),
                RawArg::Positional(v) => raw_value_to_json(v),
            }).collect::<Vec<_>>(),
        }),
    }
}

pub(super) fn raw_args_to_json(args: &[RawArg]) -> serde_json::Value {
    if args.is_empty() {
        return serde_json::Value::Bool(true);
    }
    let positional: Vec<serde_json::Value> = args
        .iter()
        .filter_map(|a| match a {
            RawArg::Positional(v) => Some(raw_value_to_json(v)),
            _ => None,
        })
        .collect();
    if positional.len() == 1 && args.iter().all(|a| matches!(a, RawArg::Positional(_))) {
        return positional.into_iter().next().unwrap();
    }
    let mut obj = serde_json::Map::new();
    for arg in args {
        match arg {
            RawArg::Named(k, v) => {
                obj.insert(k.clone(), raw_value_to_json(v));
            }
            RawArg::Positional(v) => {
                obj.insert("_".to_string(), raw_value_to_json(v));
            }
        }
    }
    serde_json::Value::Object(obj)
}
