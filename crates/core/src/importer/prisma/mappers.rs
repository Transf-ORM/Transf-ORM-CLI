use super::ast::{RawArg, RawAttr, RawModel, RawValue};
use crate::importer::ImportError;
use crate::pivot::relation::ReferentialAction;
use crate::pivot::table::{IndexColumn, IndexType, SortDirection};
use crate::pivot::types::{DbHint, DefaultFn, DefaultValue, LiteralValue, ScalarType};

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

// ── Index helpers ──────────────────────────────────────────────────────────

/// Extracts the named options shared by index and key columns.
fn index_column_with_args(name: &str, args: &[RawArg]) -> Result<IndexColumn, ImportError> {
    let mut column = IndexColumn {
        column: name.to_string(),
        sort: SortDirection::Asc,
        nulls: None,
        length: None,
    };
    for arg in args {
        match arg {
            RawArg::Named(key, value) if key == "sort" => {
                column.sort = match value.as_ident() {
                    Some("Asc") => SortDirection::Asc,
                    Some("Desc") => SortDirection::Desc,
                    _ => return Err(ImportError::schema("index sort must be Asc or Desc")),
                };
            }
            RawArg::Named(key, value) if key == "length" => {
                column.length = Some(
                    value
                        .as_int()
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|&n| n > 0)
                        .ok_or_else(|| {
                            ImportError::schema("index length must be a positive u32")
                        })?,
                );
            }
            _ => {}
        }
    }
    Ok(column)
}

/// Parses a plain column name or a column call such as `name(sort: Desc, length: 10)`.
fn extract_one_index_col(v: &RawValue) -> Result<IndexColumn, ImportError> {
    match v {
        RawValue::Ident(name) | RawValue::Str(name) => index_column_with_args(name, &[]),
        RawValue::Call(name, args) => index_column_with_args(name, args),
        _ => Err(ImportError::schema("expected an index column name")),
    }
}

/// Parses an ordered list of index columns and their arguments.
pub(super) fn extract_index_columns(v: &RawValue) -> Result<Vec<IndexColumn>, ImportError> {
    match v {
        RawValue::Array(items) => items.iter().map(extract_one_index_col).collect(),
        other => Ok(vec![extract_one_index_col(other)?]),
    }
}

/// Separates ordered column names from their non-default options.
fn split_constraint_columns(columns: Vec<IndexColumn>) -> (Vec<String>, Vec<IndexColumn>) {
    let names = columns.iter().map(|c| c.column.clone()).collect();
    let options = columns
        .into_iter()
        .filter(|c| c.sort != SortDirection::Asc || c.length.is_some() || c.nulls.is_some())
        .collect();
    (names, options)
}

/// Extracts ordered names and options for a block-level id or unique constraint.
pub(super) fn extract_constraint_columns(
    attr: &RawAttr,
) -> Result<(Vec<String>, Vec<IndexColumn>), ImportError> {
    let columns = attr
        .named("fields")
        .or_else(|| attr.positional(0))
        .map(extract_index_columns)
        .transpose()?
        .unwrap_or_default();
    Ok(split_constraint_columns(columns))
}

/// Extracts options for a field-level id or unique constraint.
pub(super) fn extract_field_constraint_columns(
    field_name: &str,
    attr: &RawAttr,
) -> Result<(Vec<String>, Vec<IndexColumn>), ImportError> {
    Ok(split_constraint_columns(vec![index_column_with_args(
        field_name, &attr.args,
    )?]))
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

pub(super) fn map_db_hint(path: &str, args: &[RawArg]) -> Option<DbHint> {
    let hint = path.strip_prefix("db.")?;

    // Helper: first positional int argument.
    let first_int = || -> Option<i64> {
        args.iter().find_map(|a| match a {
            RawArg::Positional(v) => v.as_int(),
            RawArg::Named(_, v) => v.as_int(),
        })
    };

    // Read precision and scale without truncating large or negative integers.
    let two_ints = || -> (Option<u32>, Option<u32>) {
        let read = |name: &str, index: usize| {
            let named = args.iter().find_map(|a| match a {
                RawArg::Named(k, v) if k == name => Some(v),
                _ => None,
            });
            let positional = args
                .iter()
                .filter_map(|a| match a {
                    RawArg::Positional(v) => Some(v),
                    _ => None,
                })
                .nth(index);
            named
                .or(positional)
                .and_then(RawValue::as_int)
                .and_then(|n| u32::try_from(n).ok())
        };
        (read("precision", 0), read("scale", 1))
    };

    // Helper: optional precision arg (defaults to 0 when omitted, e.g. `@db.Time`).
    let precision = || first_int().unwrap_or(0) as u8;

    Some(match hint {
        // ── String ───────────────────────────────────────────────────────
        "VarChar" => DbHint::VarChar {
            length: first_int()? as u32,
        },
        "Char" => DbHint::Char {
            length: first_int()? as u32,
        },
        "Text" => DbHint::Text,
        "TinyText" => DbHint::TinyText,
        "MediumText" => DbHint::MediumText,
        "LongText" => DbHint::LongText,
        // ── Integer ──────────────────────────────────────────────────────
        "SmallInt" => DbHint::SmallInt,
        "Int" | "Integer" => DbHint::Int,
        "BigInt" => DbHint::BigInt,
        "TinyInt" => DbHint::TinyInt,
        "MediumInt" => DbHint::MediumInt,
        "Year" => DbHint::Year,
        // ── Float ────────────────────────────────────────────────────────
        "Float" => DbHint::Float,
        "DoublePrecision" => DbHint::DoublePrecision,
        "Real" => DbHint::Real,
        "Decimal" | "Numeric" => {
            let (p, s) = two_ints();
            DbHint::Numeric {
                precision: p?,
                scale: s?,
            }
        }
        // ── Binary / blob ─────────────────────────────────────────────────
        "VarBinary" => DbHint::VarBinary {
            length: first_int()? as u32,
        },
        "Binary" => DbHint::Binary {
            length: first_int()? as u32,
        },
        "TinyBlob" => DbHint::TinyBlob,
        "Blob" => DbHint::Blob,
        "MediumBlob" => DbHint::MediumBlob,
        "LongBlob" => DbHint::LongBlob,
        "ByteA" => DbHint::ByteA,
        "Bit" | "VarBit" => DbHint::Bit {
            length: first_int().map(|n| n as u32),
        },
        // ── Date / time ──────────────────────────────────────────────────
        "Date" => DbHint::Date,
        "Time" => DbHint::Time {
            precision: precision(),
        },
        "DateTime" => DbHint::DateTime {
            precision: precision(),
        },
        "Timestamp" => DbHint::Timestamp {
            precision: precision(),
        },
        "Timestamptz" => DbHint::Timestamptz,
        "Timetz" => DbHint::Timetz,
        "Interval" => DbHint::Interval,
        // ── PostgreSQL-specific ───────────────────────────────────────────
        "Uuid" => DbHint::Uuid,
        "Inet" => DbHint::Inet,
        "Cidr" => DbHint::Cidr,
        "Xml" => DbHint::Xml,
        "Money" => DbHint::Money,
        "Oid" => DbHint::Oid,
        other => DbHint::Custom {
            type_expr: other.to_string(),
        },
    })
}

pub(super) fn map_default_value(v: &RawValue) -> Option<DefaultValue> {
    match v {
        RawValue::Str(s) => Some(DefaultValue::Literal(LiteralValue::String(s.clone()))),
        RawValue::Int(n) => Some(DefaultValue::Literal(LiteralValue::Int(*n))),
        RawValue::Float(f) => Some(DefaultValue::Literal(LiteralValue::Float(*f))),
        RawValue::Ident(s) => match s.as_str() {
            "true" => Some(DefaultValue::Literal(LiteralValue::Bool(true))),
            "false" => Some(DefaultValue::Literal(LiteralValue::Bool(false))),
            other => Some(DefaultValue::Literal(LiteralValue::String(
                other.to_string(),
            ))),
        },
        RawValue::Call(name, args) => match name.as_str() {
            "autoincrement" => Some(DefaultValue::Function(DefaultFn::AutoIncrement)),
            "now" => Some(DefaultValue::Function(DefaultFn::Now)),
            "uuid" => Some(DefaultValue::Function(DefaultFn::Uuid)),
            "cuid" => Some(DefaultValue::Function(DefaultFn::Cuid)),
            "cuid2" => Some(DefaultValue::Function(DefaultFn::Cuid2)),
            "ulid" => Some(DefaultValue::Function(DefaultFn::Ulid)),
            "dbgenerated" => {
                let expr = args
                    .iter()
                    .find_map(|a| match a {
                        RawArg::Positional(v) => v.as_str().map(String::from),
                        _ => None,
                    })
                    .unwrap_or_default();
                Some(DefaultValue::Raw(expr))
            }
            _ => None,
        },
        RawValue::Array(_) => None,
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
