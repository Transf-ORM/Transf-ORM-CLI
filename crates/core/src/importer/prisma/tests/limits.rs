//! Nesting depth limit and the errors it reports.

use super::*;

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
