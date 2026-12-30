//! `assert` outside tests and outside the blocks that only a type checker reads.
use super::extents::{type_checking_blocks, within};
use super::helpers::of_kinds;
use super::support::Hit;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, Visit};

/// The imports that make the file one of tests.
static TEST_IMPORTS: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(^ (import_name 'import' (| #pytest #unittest (dotted_as_name #pytest ..) (dotted_as_name #unittest ..) (dotted_as_names .. (| #pytest #unittest) ..))))",
        "(^ (import_from 'from' #pytest|unittest 'import' ..))",
        "(^ (import_from 'from' (dotted_name #unittest '.' ..) 'import' ..))",
    ])
});

/// A test function, or a test case class.
static TESTS: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&["(funcdef 'def' NAME/^test/ ..)", "(classdef 'class' NAME '(' (^ NAME/TestCase$/) ..)"])
});

fn shapes(written: &[&str]) -> Vec<Shape> {
    written.iter().filter_map(|shape| Shape::parse(shape).ok()).collect()
}

/// An assert that checks something when the program runs, and so is lost under `-O`.
#[must_use]
pub fn runtime_assert(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if TEST_IMPORTS.iter().any(|shape| shape.matches(root)) {
        return Vec::new();
    }
    let typing_only = type_checking_blocks(root);
    of_kinds(root, &["assert_stmt"])
        .into_iter()
        .filter(|assert| !in_test(assert) && !within(&assert.node.span, &typing_only))
        .map(|assert| Hit::at(assert.node.span))
        .collect()
}

fn in_test(assert: &Visit<'_>) -> bool {
    assert.ancestors.iter().any(|ancestor| {
        matches!(ancestor.kind.as_str(), "funcdef" | "classdef") && TESTS.iter().any(|shape| shape.matches(ancestor))
    })
}

#[cfg(test)]
mod tests {
    use super::{TEST_IMPORTS, TESTS};

    #[test]
    fn every_written_shape_is_read() {
        assert_eq!(TEST_IMPORTS.len(), 3);
        assert_eq!(TESTS.len(), 2);
    }
}
