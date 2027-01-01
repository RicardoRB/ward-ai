//! Read-only navigation over a syntax tree, shared by the checks.
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kind the frontends give a comment node.
pub const COMMENT_KIND: &str = "comment";

/// A node with its ancestors, root first.
#[derive(Debug, Clone)]
pub struct Visit<'a> {
    /// The node.
    pub node: &'a SyntaxNode,
    /// The nodes above it, root first.
    pub ancestors: Vec<&'a SyntaxNode>,
}

impl<'a> Visit<'a> {
    /// The parent, when the node is not the root.
    #[must_use]
    pub fn parent(&self) -> Option<&'a SyntaxNode> {
        self.ancestors.last().copied()
    }

    /// The ancestors followed by the node itself.
    #[must_use]
    pub fn chain(&self) -> Vec<&'a SyntaxNode> {
        let mut chain = self.ancestors.clone();
        chain.push(self.node);
        chain
    }
}

/// The nodes whose kind `wanted` accepts, in source order, each with its ancestors.
pub fn visits<'a>(root: &'a SyntaxNode, wanted: &dyn Fn(&str) -> bool) -> Vec<Visit<'a>> {
    visits_where(root, wanted, &|_| true)
}

/// The visits of [`visits`] that `keep` accepts. A node that it turns down costs no copy of its ancestors.
pub fn visits_where<'a>(root: &'a SyntaxNode, wanted: &dyn Fn(&str) -> bool, keep: &dyn Fn(&Visit<'a>) -> bool) -> Vec<Visit<'a>> {
    let mut found = Vec::new();
    collect(root, &mut Vec::new(), (wanted, keep), &mut found);
    found
}

/// Which kinds are looked at, and which of their visits are wanted.
type Wanted<'f, 'a> = (&'f dyn Fn(&str) -> bool, &'f dyn Fn(&Visit<'a>) -> bool);

fn collect<'a>(node: &'a SyntaxNode, ancestors: &mut Vec<&'a SyntaxNode>, asked: Wanted<'_, 'a>, found: &mut Vec<Visit<'a>>) {
    if (asked.0)(&node.kind) {
        // the visit borrows the stack for the question, and only a kept one copies it
        let visit = Visit { node, ancestors: std::mem::take(ancestors) };
        if (asked.1)(&visit) {
            found.push(visit.clone());
        }
        *ancestors = visit.ancestors;
    }
    ancestors.push(node);
    for child in &node.children {
        collect(child, ancestors, asked, found);
    }
    ancestors.pop();
}

pub(super) fn is_token(node: &SyntaxNode) -> bool {
    node.children.is_empty() && node.fields.contains_key("text") && node.kind != COMMENT_KIND
}

/// The token leaves below `node` that carry text, in source order.
#[must_use]
pub fn leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    collect_leaves(node, &mut out);
    out
}

fn collect_leaves<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        if is_token(node) {
            out.push(node);
        }
        return;
    }
    node.children
        .iter()
        .for_each(|child| collect_leaves(child, out));
}

/// The first of [`leaves`], found without collecting the others.
#[must_use]
pub fn first_leaf(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.children.is_empty() {
        return is_token(node).then_some(node);
    }
    node.children.iter().find_map(first_leaf)
}

fn token_text(leaf: &SyntaxNode) -> &str {
    leaf.fields.get("text").map_or("", String::as_str)
}

/// The text of the leaves below `node`, joined without separators.
#[must_use]
pub fn text(node: &SyntaxNode) -> String {
    leaves(node).into_iter().map(token_text).collect()
}

/// The text of the leaves below `node`, separated by one space.
#[must_use]
pub fn spaced_text(node: &SyntaxNode) -> String {
    leaves(node)
        .into_iter()
        .map(token_text)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The text of one leaf, empty when it has none.
#[must_use]
pub fn leaf_text(leaf: &SyntaxNode) -> &str {
    token_text(leaf)
}
