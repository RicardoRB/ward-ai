//! A name with a leading or trailing underscore that a destructuring pattern declares where the
//! author chose it: a rename target, an array element or a rest element. A shorthand property is
//! named where the object is declared, so it is left alone.

use super::support::{leaf_texts, nodes_of, sort_by_start};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Names that the platform fixes.
const FIXED: [&str; 3] = ["__proto__", "__dirname", "__filename"];

/// The findings of `inner` with the chosen names of patterns.
#[derive(Debug, Clone)]
pub struct DanglingNameCheck<C> {
    inner: C,
    message: String,
}

impl<C> DanglingNameCheck<C> {
    /// The check.
    #[must_use]
    pub const fn new(inner: C, message: String) -> Self {
        Self { inner, message }
    }
}

impl<C: RuleCheck> RuleCheck for DanglingNameCheck<C> {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = self.inner.matches(root, unit);
        let mut listed: BTreeSet<usize> = found.iter().filter_map(|matched| Some(matched.span?.start_offset())).collect();
        for declaration in nodes_of(root, "variableDeclaration") {
            let Some(pattern) = declaration.children.first().filter(|_| !is_ambient(declaration)) else {
                continue;
            };
            let chosen = chosen_names(pattern).into_iter().filter(|name| dangles(name) && listed.insert(name.span.start_offset()));
            found.extend(chosen.map(|name| RuleMatch::at(name.span, self.message.clone())));
        }
        sort_by_start(&mut found);
        found
    }
}

/// Whether the declaration is one of `declare`, which names what exists elsewhere.
fn is_ambient(declaration: &SyntaxNode) -> bool {
    declaration.children.iter().any(|child| child.kind == "'declare'")
}

fn dangles(name: &SyntaxNode) -> bool {
    let text = leaf_texts(name).concat();
    let dangling = text.starts_with('_') || text.ends_with('_');
    dangling && text.chars().any(|c| c != '_') && !FIXED.contains(&text.as_str())
}

/// The names of `pattern` that stand after `:` or `...`, or as an element of an array.
fn chosen_names(pattern: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    if matches!(pattern.kind.as_str(), "assignable" | "arrayLiteral" | "objectLiteral") {
        collect(pattern, &mut found);
    }
    found
}

fn collect<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let after_marker = node.children.windows(2).filter(|pair| matches!(pair[0].kind.as_str(), "':'" | "'...'" | "Ellipsis"));
    found.extend(after_marker.filter_map(|pair| sole_name(&pair[1])));
    if node.kind == "arrayElement" {
        found.extend(node.children.first().and_then(target));
    }
    node.children.iter().for_each(|child| collect(child, found));
}

/// The name that an element declares: itself, or the left side of its default.
fn target(element: &SyntaxNode) -> Option<&SyntaxNode> {
    match element.children.as_slice() {
        [left, equals, _] if equals.kind == "'='" => sole_name(left),
        _ => sole_name(element),
    }
}

/// The identifier that `node` wraps and nothing else.
fn sole_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "Identifier" {
        return Some(node);
    }
    match node.children.as_slice() {
        [only] => sole_name(only),
        _ => None,
    }
}
