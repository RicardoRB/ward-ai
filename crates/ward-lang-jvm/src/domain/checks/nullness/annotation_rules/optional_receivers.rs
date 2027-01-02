//! What the `get-on-empty-optional` rule needs to know about a receiver name.
use super::syntax::{self, first};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const DECLARATIONS: [&str; 3] = [
    "formalParameter",
    "localVariableDeclaration",
    "fieldDeclaration",
];
const OPTIONAL_TYPES: [&str; 2] = ["Optional", "java.util.Optional"];

/// The names that every declaration of `root` gives an `Optional` type.
pub(super) fn names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut optional = BTreeSet::new();
    let mut other = BTreeSet::new();
    for visit in visits(root, &|kind| DECLARATIONS.contains(&kind)) {
        let written = first(visit.node, "typeType").map(text).unwrap_or_default();
        let raw = written.split('<').next().unwrap_or_default();
        let target = if OPTIONAL_TYPES.contains(&raw) {
            &mut optional
        } else {
            &mut other
        };
        all_descendants(visit.node)
            .into_iter()
            .filter(|node| node.kind == "variableDeclaratorId")
            .for_each(|node| {
                target.insert(text(node));
            });
    }
    optional.retain(|name| !other.contains(name));
    optional
}

/// Whether `body` assigns `name` before the source position of `usage`.
pub(super) fn reassigned_before(body: &SyntaxNode, name: &str, usage: &SyntaxNode) -> bool {
    syntax::expressions(Some(body)).into_iter().any(|expression| {
        syntax::operator(expression) == "="
            && expression.span.start_offset() < usage.span.start_offset()
            && expression
                .children
                .first()
                .is_some_and(|target| syntax::name(target) == name)
    })
}
