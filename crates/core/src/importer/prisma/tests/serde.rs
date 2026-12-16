//! Pivot JSON: backward compatibility and camelCase keys.

use super::*;
use crate::pivot::relation::RelationKind;
use crate::pivot::table::SortDirection;
use crate::pivot::types::{DbHint, ScalarType};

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
