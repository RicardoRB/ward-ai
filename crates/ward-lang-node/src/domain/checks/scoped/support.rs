//! What the scoped checks share: the wrapper that hands them the scopes, and small tree readers.

use ward_analysis_api::domain::scope::NameReference;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;

const COMMENT: &str = "comment";
const TEXT: &str = "text";
const IDENTIFIER: &str = "Identifier";

/// A check that reads the scopes of a unit.
pub trait ViewedCheck: Send + Sync {
    /// The places in `root`, the tree of `unit`, where the check fails, given its scopes.
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch>;
}

/// A [`ViewedCheck`] run as a rule check: it finds nothing when the unit has no scopes.
#[derive(Debug, Clone)]
pub struct Scoped<C>(pub C);

impl<C: ViewedCheck> RuleCheck for Scoped<C> {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        views
            .scopes
            .as_ref()
            .map_or_else(Vec::new, |view| self.0.scoped(root, unit, view))
    }
}

/// The references of a file by where they stand, so that those in a span are found without
/// reading them all.
pub struct ReferencesByPlace<'s>(Vec<&'s NameReference>);

impl<'s> ReferencesByPlace<'s> {
    /// The index of `references`.
    #[must_use]
    pub fn new(references: &'s [NameReference]) -> Self {
        let mut sorted: Vec<&NameReference> = references.iter().collect();
        sorted.sort_by_key(|reference| reference.span.start_offset());
        Self(sorted)
    }

    /// The references inside `span`, in source order.
    pub fn inside<'a>(&'a self, span: &'a Span) -> impl Iterator<Item = &'s NameReference> + 'a {
        let first = self.0.partition_point(|reference| reference.span.start_offset() < span.start_offset());
        self.0[first..]
            .iter()
            .copied()
            .take_while(|reference| reference.span.start_offset() <= span.end_offset())
            .filter(|reference| covers(span, &reference.span))
    }
}

/// The message with `{value}` replaced by `value`.
pub fn fill(message: &str, value: &str) -> String {
    message.replace("{value}", value)
}

/// The children of `node` that are not comments.
pub fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|c| c.kind != COMMENT).collect()
}

/// The first direct child of `node` of `kind`.
pub fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// Every direct child of `node` of `kind`.
pub fn children<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

/// Whether `node` has a direct child of `kind`.
pub fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

/// The text of a node's leaves, comments left out.
pub fn text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append(node, &mut out);
    out
}

fn append(node: &SyntaxNode, out: &mut String) {
    if node.kind == COMMENT {
        return;
    }
    if node.children.is_empty() {
        out.push_str(node.fields.get(TEXT).map_or("", String::as_str));
    }
    for child in &node.children {
        append(child, out);
    }
}

/// The text of each leaf under the node, in source order.
pub fn leaf_texts(node: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    collect_leaves(node, &mut out);
    out
}

fn collect_leaves(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields.get(TEXT).cloned().unwrap_or_default());
    }
    for child in &node.children {
        collect_leaves(child, out);
    }
}

/// The first `Identifier` token under the node, depth first.
pub fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == IDENTIFIER {
        return Some(node);
    }
    node.children.iter().find_map(first_identifier)
}

/// The first `Identifier` leaf under the node, depth first.
pub fn first_identifier_leaf(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.children.is_empty() {
        return (node.kind == IDENTIFIER).then_some(node);
    }
    node.children.iter().find_map(first_identifier_leaf)
}

/// Whether `outer` holds the offset: from its start, before its end.
pub const fn holds_offset(outer: &Span, offset: usize) -> bool {
    outer.start_offset() <= offset && offset < outer.end_offset()
}

/// Whether `outer` covers all of `inner`.
pub const fn covers(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// The nodes of `kind` under `root`, the root included, in source order.
pub fn nodes_of<'t>(root: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    let mut found = Vec::new();
    collect_kind(root, kind, &mut found);
    found
}

fn collect_kind<'t>(node: &'t SyntaxNode, kind: &str, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    for child in &node.children {
        collect_kind(child, kind, found);
    }
}

/// Sorts matches by the start of their span.
pub fn sort_by_start(matches: &mut [RuleMatch]) {
    matches.sort_by_key(|m| m.span.map_or(0, |span| span.start_offset()));
}
