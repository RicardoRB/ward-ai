//! Reads of a Java syntax tree that the nullness checks share: notes, kinds and operators.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

pub(super) use super::super::annotation_bugs::NULLABLE;
pub(super) use super::super::null_flow::syntax::{annotations, first, simple_name};

/// The kinds of type declaration the checks read.
pub(super) const TYPES: [&str; 2] = ["classDeclaration", "interfaceDeclaration"];

/// The number of children of a binary expression: left side, operator, right side.
pub(super) const BINARY: usize = 3;

const NESTED: [&str; 2] = ["lambdaExpression", "classBody"];

/// The annotations of one declaration: their nodes and their simple names.
#[derive(Debug, Clone, Default)]
pub(super) struct Notes<'a> {
    pub nodes: Vec<&'a SyntaxNode>,
    pub names: BTreeSet<String>,
}

impl<'a> Notes<'a> {
    /// The notes of `nodes`.
    pub fn of(nodes: Vec<&'a SyntaxNode>) -> Self {
        let names = nodes.iter().map(|node| simple_name(node)).collect();
        Self { nodes, names }
    }

    /// These notes followed by `more`.
    #[must_use]
    pub fn merged(&self, more: Vec<&'a SyntaxNode>) -> Self {
        let mut all = self.nodes.clone();
        all.extend(more);
        Self::of(all)
    }

    /// Whether the declaration carries an annotation named `name`.
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// Whether an annotation says the declaration may be null.
    pub fn nullable(&self) -> bool {
        NULLABLE.iter().any(|name| self.has(name))
    }

    /// Whether an annotation says the declaration is never null.
    pub fn non_null(&self) -> bool {
        self.has("NonNull") || self.has("Nonnull") || self.has("NotNull")
    }
}

/// The notes written directly in `holder`.
pub(super) fn notes_in(holder: &SyntaxNode) -> Notes<'_> {
    Notes::of(annotations(holder))
}

/// Whether the type is a primitive that is not an array.
pub(super) fn is_primitive(node: &SyntaxNode) -> bool {
    first(node, "primitiveType").is_some() && !is_array(node)
}

/// Whether the type has array brackets.
pub(super) fn is_array(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| text(child) == "[")
}

/// The first node of `kind` below `node` in source order, not entering a subtree of a kind in
/// `skip`.
pub(super) fn first_descendant<'a>(
    node: &'a SyntaxNode,
    kind: &str,
    skip: &[&str],
) -> Option<&'a SyntaxNode> {
    for child in &node.children {
        if child.kind == kind {
            return Some(child);
        }
        if !skip.contains(&child.kind.as_str())
            && let Some(found) = first_descendant(child, kind, skip)
        {
            return Some(found);
        }
    }
    None
}

/// The nodes of the given kinds in `body`, not entering lambdas or local classes.
pub(super) fn scan<'a>(body: Option<&'a SyntaxNode>, kinds: &[&str]) -> Vec<&'a SyntaxNode> {
    let mut out = Vec::new();
    if let Some(node) = body {
        scan_into(node, kinds, &mut out);
    }
    out
}

fn scan_into<'a>(node: &'a SyntaxNode, kinds: &[&str], out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if kinds.contains(&child.kind.as_str()) {
            out.push(child);
        }
        let nested = NESTED.contains(&child.kind.as_str()) || TYPES.contains(&child.kind.as_str());
        if !nested {
            scan_into(child, kinds, out);
        }
    }
}

/// The expression nodes in `body`.
pub(super) fn expressions(body: Option<&SyntaxNode>) -> Vec<&SyntaxNode> {
    scan(body, &["expression"])
}

/// The operator of a binary expression: its middle child, or empty.
pub(super) fn operator(expression: &SyntaxNode) -> String {
    let parts = &expression.children;
    if parts.len() == BINARY && parts[0].kind == "expression" {
        text(&parts[1])
    } else {
        String::new()
    }
}

/// Whether the expression is the literal `null`.
pub(super) fn is_null(expression: &SyntaxNode) -> bool {
    text(expression) == "null"
}

/// The text of the expression without a leading `this.`.
pub(super) fn name(expression: &SyntaxNode) -> String {
    let written = text(expression);
    written
        .strip_prefix("this.")
        .map_or_else(|| written.clone(), str::to_owned)
}

/// The class a type or created name refers to, without type arguments.
pub(super) fn base_name(node: &SyntaxNode) -> String {
    let written = text(node);
    written
        .split('<')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// Whether the body cannot complete: it throws outside of any condition and never returns.
pub(super) fn always_throws(body: Option<&SyntaxNode>) -> bool {
    let Some(block) = body else {
        return false;
    };
    let throws = block
        .children
        .iter()
        .filter_map(|holder| first(holder, "statement"))
        .any(|statement| starts(statement, "throw"));
    throws && !returns(block)
}

/// Whether the statement starts with `word`.
pub(super) fn starts(statement: &SyntaxNode, word: &str) -> bool {
    statement.children.first().is_some_and(|first| text(first) == word)
}

/// Whether a `return` statement sits in `node`, outside of lambdas and local classes.
pub(super) fn returns(node: &SyntaxNode) -> bool {
    scan(Some(node), &["statement"])
        .into_iter()
        .any(|statement| starts(statement, "return"))
}
