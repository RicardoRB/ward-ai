//! Nodes that must, or must not, sit inside an enclosing construct.
use super::support::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

/// What the ancestors of a node are measured against.
pub struct Boundary {
    /// The kinds that enclose the node.
    pub allowed: BTreeSet<String>,
    /// The kinds the search stops at.
    pub stop: BTreeSet<String>,
}

fn enclosed(ancestors: &[&SyntaxNode], boundary: &Boundary) -> bool {
    for index in (0..ancestors.len()).rev() {
        let kind = ancestors[index].kind.as_str();
        if boundary.allowed.contains(kind) {
            return true;
        }
        if boundary.stop.contains(kind) {
            return index > 0 && boundary.allowed.contains(ancestors[index - 1].kind.as_str());
        }
    }
    false
}

/// Whether the first child of `node` is a token of kind `first`, or `first` is not given: a name
/// such as `awaitable` has the text of the keyword and not its token.
fn starts_with_token(node: &SyntaxNode, first: Option<&str>) -> bool {
    first.is_none_or(|kind| node.children.first().is_some_and(|child| child.kind == kind))
}

/// The nodes of `kinds` (with text matching `pattern`, when given) reported when they are
/// `inside` the boundary, or when they are not.
pub fn ancestor_check(
    kinds: BTreeSet<String>,
    boundary: Boundary,
    inside: bool,
    pattern: Option<JavaRegex>,
    first_token: Option<String>,
) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kinds.contains(kind))
            .into_iter()
            .filter(|visit| {
                starts_with_token(visit.node, first_token.as_deref())
                    && pattern
                        .as_ref()
                        .is_none_or(|p| p.is_match(&text(visit.node)))
                        && enclosed(&visit.ancestors, &boundary) == inside
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
