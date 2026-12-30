//! `assert` outside tests and outside the blocks that only a type checker reads.
use super::extents::{Extent, extent, within};
use super::scope_names::FileNames;
use super::helpers::of_kinds;
use super::support::Hit;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Shape, Visit, text};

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
    let typing_only = typing_blocks(root);
    of_kinds(root, &["assert_stmt"])
        .into_iter()
        .filter(|assert| !in_test(assert) && !within(&assert.node.span, &typing_only))
        .map(|assert| Hit::at(assert.node.span))
        .collect()
}

/// The blocks of `if TYPE_CHECKING:` with the name imported from `typing`.
fn typing_blocks(root: &SyntaxNode) -> Vec<Extent> {
    let file = FileNames::new(root);
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter(|visit| {
            let condition = visit.node.children.get(1).map(text).unwrap_or_default();
            file.imported_as(&visit.ancestors, condition.trim())
                .is_some_and(|meant| matches!(meant.as_str(), "typing.TYPE_CHECKING" | "typing_extensions.TYPE_CHECKING"))
        })
        .filter_map(|visit| visit.node.children.iter().find(|c| c.kind == "block").and_then(extent))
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
