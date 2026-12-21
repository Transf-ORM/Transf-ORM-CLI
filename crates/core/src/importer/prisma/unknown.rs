//! Records what the importer does not map to the pivot, so nothing is lost silently.
//!
//! Every attribute goes through one of the `record_*` functions:
//! - an attribute the importer does not know is stored whole (`prisma.shardKey`,
//!   `prisma.field.email.omit`);
//! - the arguments it does not read on an attribute it knows are stored under the
//!   attribute name followed by `.args` (`prisma.field.id.id.args`).
//!
//! When the importer starts reading a new argument, add it to the matching list here.

use std::collections::HashMap;

use super::ast::{RawArg, RawAttr, RawField, RawModel, RawTypeAlias, RawValue};
use super::mappers;
use crate::pivot::metadata::{OrmMetadata, UnknownFeature};
use crate::pivot::DatabaseKind;

fn push(metadata: &mut OrmMetadata, name: String, args: &[RawArg]) {
    metadata.unknown_features.push(UnknownFeature {
        name,
        value: mappers::raw_args_to_json(args),
        recoverable: true,
    });
}

/// Records the arguments of the known attribute `attr` that are not read: all but the
/// first `positional` ones and the `named` ones.
fn push_unread_args(
    metadata: &mut OrmMetadata,
    name: String,
    attr: &RawAttr,
    positional: usize,
    named: &[&str],
) {
    let mut seen = 0;
    let unread: Vec<RawArg> = attr
        .args
        .iter()
        .filter(|arg| match arg {
            RawArg::Named(key, _) => !named.contains(&key.as_str()),
            RawArg::Positional(_) => {
                seen += 1;
                seen > positional
            }
        })
        .cloned()
        .collect();
    if !unread.is_empty() {
        push(metadata, format!("{name}.args"), &unread);
    }
}

/// Records the unread attributes of a field that becomes a column, including the ones
/// inherited from its type alias.
pub(super) fn record_column_attrs(
    metadata: &mut OrmMetadata,
    field: &RawField,
    alias_attrs: &[RawAttr],
    database: &DatabaseKind,
) {
    // An alias attribute redefined by the field is replaced, not lost
    let inherited = alias_attrs.iter().filter(|alias| {
        let is_native = alias.path.starts_with("db.");
        !field
            .attrs
            .iter()
            .any(|own| own.path == alias.path || (is_native && own.path.starts_with("db.")))
    });
    for attr in field.attrs.iter().chain(inherited) {
        let name = format!("prisma.field.{}.{}", field.name, attr.path);
        match attr.path.as_str() {
            "id" | "unique" => push_unread_args(metadata, name, attr, 0, &["map"]),
            // `value` and `map` belong to the default value itself (#250)
            "default" => push_unread_args(metadata, name, attr, 1, &["value", "map"]),
            "map" => push_unread_args(metadata, name, attr, 1, &[]),
            "updatedAt" | "ignore" => push_unread_args(metadata, name, attr, 0, &[]),
            path if path.starts_with("db.") => {
                match mappers::native_type_arg_count(path, &attr.args, database) {
                    Some(count) => push_unread_args(metadata, name, attr, count, &[]),
                    None => push(metadata, name, &attr.args),
                }
            }
            _ => push(metadata, name, &attr.args),
        }
    }
}

/// Records the unread attributes of a field whose type is a model.
pub(super) fn record_relation_field_attrs(metadata: &mut OrmMetadata, field: &RawField) {
    for attr in &field.attrs {
        let name = format!("prisma.field.{}.{}", field.name, attr.path);
        match attr.path.as_str() {
            "relation" => {
                let mut read = vec!["name"];
                // Only the side that declares `fields:` describes the foreign key
                let is_owner = attr
                    .named("fields")
                    .is_some_and(|v| !v.as_string_array().is_empty());
                if is_owner {
                    read.extend(["fields", "references", "map"]);
                    read.extend(["onDelete", "onUpdate"].into_iter().filter(|key| {
                        attr.named(key)
                            .and_then(RawValue::as_ident)
                            .and_then(mappers::parse_referential_action)
                            .is_some()
                    }));
                }
                let positional = usize::from(attr.named("name").is_none());
                push_unread_args(metadata, name, attr, positional, &read);
            }
            "ignore" => push_unread_args(metadata, name, attr, 0, &[]),
            _ => push(metadata, name, &attr.args),
        }
    }
}

/// Records the unread block attributes (`@@...`) of a model.
pub(super) fn record_block_attrs(metadata: &mut OrmMetadata, attrs: &[RawAttr]) {
    // Position of a repeatable attribute among those with the same name, so its
    // arguments can be put back on the right one
    let mut positions: HashMap<&str, usize> = HashMap::new();
    for attr in attrs {
        let path = attr.path.as_str();
        let position = positions.entry(path).or_default();
        let nth = format!("prisma.{path}[{position}]");
        *position += 1;
        match path {
            "id" => push_unread_key_args(metadata, "prisma.id".to_string(), attr, &["map"], &[]),
            "unique" => push_unread_key_args(metadata, nth, attr, &["map"], &[]),
            "index" | "fulltext" => {
                let mut read = vec!["map", "clustered"];
                // `name:` is only the fallback of `map:`
                if attr.named("map").is_none() {
                    read.push("name");
                }
                let type_is_read = attr.named("type").is_some_and(|v| v.as_ident().is_some());
                if path == "index" && type_is_read {
                    read.push("type");
                }
                push_unread_key_args(metadata, nth, attr, &read, &["sort", "length", "ops"]);
            }
            _ => record_naming_attr(metadata, attr),
        }
    }
}

/// Same as [`push_unread_args`] for an attribute with a column list. The list is
/// recorded too when a column has an argument other than `column_args`
/// (`@@id([a(sort: Desc)])`).
fn push_unread_key_args(
    metadata: &mut OrmMetadata,
    name: String,
    attr: &RawAttr,
    named: &[&str],
    column_args: &[&str],
) {
    let is_read = |column: &RawValue| match column {
        RawValue::Call(_, args) => args
            .iter()
            .all(|a| matches!(a, RawArg::Named(key, _) if column_args.contains(&key.as_str()))),
        _ => true,
    };
    let columns_are_read = match attr.named("fields").or_else(|| attr.positional(0)) {
        Some(RawValue::Array(columns)) => columns.iter().all(is_read),
        Some(column) => is_read(column),
        None => true,
    };
    let mut named = named.to_vec();
    let mut positional = 0;
    if columns_are_read {
        named.push("fields");
        positional = usize::from(attr.named("fields").is_none());
    }
    push_unread_args(metadata, name, attr, positional, &named);
}

/// Records what is unread on `@@map`, `@@schema` and `@@ignore`, or the whole attribute
/// if it is another one.
fn record_naming_attr(metadata: &mut OrmMetadata, attr: &RawAttr) {
    let name = format!("prisma.{}", attr.path);
    match attr.path.as_str() {
        "map" | "schema" => push_unread_args(metadata, name, attr, 1, &[]),
        "ignore" => push_unread_args(metadata, name, attr, 0, &[]),
        _ => push(metadata, name, &attr.args),
    }
}

/// Records the unread attributes of a view and of its fields.
///
/// Only the name of a view column is mapped, so its other attributes are recorded.
pub(super) fn record_view_attrs(
    metadata: &mut OrmMetadata,
    view: &RawModel,
    type_aliases: &HashMap<String, RawTypeAlias>,
) {
    for attr in &view.block_attrs {
        record_naming_attr(metadata, attr);
    }
    for field in &view.fields {
        let alias_attrs = type_aliases
            .get(&field.base_type)
            .map_or(&[][..], |alias| &alias.attrs);
        let field_name = |attr: &RawAttr| format!("prisma.field.{}.{}", field.name, attr.path);
        for attr in &field.attrs {
            match attr.path.as_str() {
                "map" => push_unread_args(metadata, field_name(attr), attr, 1, &[]),
                "ignore" => push_unread_args(metadata, field_name(attr), attr, 0, &[]),
                _ => push(metadata, field_name(attr), &attr.args),
            }
        }
        for attr in alias_attrs {
            if field.attr(&attr.path).is_none() {
                push(metadata, field_name(attr), &attr.args);
            }
        }
    }
}

/// Records what is unread on a block attribute of an enum.
pub(super) fn record_enum_attr(metadata: &mut OrmMetadata, attr: &RawAttr) {
    match attr.path.as_str() {
        "map" | "schema" => record_naming_attr(metadata, attr),
        path => push(metadata, format!("prisma.{path}"), &attr.args),
    }
}

/// Records what is unread on an attribute of the enum value `value`.
pub(super) fn record_enum_value_attr(metadata: &mut OrmMetadata, value: &str, attr: &RawAttr) {
    let name = format!("prisma.value.{value}.{}", attr.path);
    match attr.path.as_str() {
        "map" => push_unread_args(metadata, name, attr, 1, &[]),
        _ => push(metadata, name, &attr.args),
    }
}
