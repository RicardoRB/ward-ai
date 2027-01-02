//! Reads the shapes of the C# syntax tree that the scope analysis and the lowering share.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// A scan that reads the tree alone.
pub(super) type TreeScan = fn(&SyntaxNode) -> Vec<Span>;

/// The children of an assignment expression: a target, an assignment operator and a value.
pub const ASSIGNMENT_PARTS: usize = 3;

/// The children of an `if` statement without `else`: `if`, `(`, the condition, `)` and the body.
pub const IF_WITHOUT_ELSE_PARTS: usize = 5;

/// The position of the body among the children of an `if` statement.
pub const IF_BODY_INDEX: usize = 4;

/// The kind of the rule that names a declaration or a use.
pub const IDENTIFIER: &str = "identifier";

/// Declarations that are bodies of their own, so a statement does not enter them.
pub const OTHER_BODIES: &[&str] = &[
    "local_function_declaration",
    "class_declaration",
    "struct_declaration",
    "union_declaration",
    "record_declaration",
    "interface_declaration",
    "enum_declaration",
];

/// The text of the tokens under `node`, joined without a separator.
#[must_use]
pub fn text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append(node, &mut out);
    out
}

fn append(node: &SyntaxNode, out: &mut String) {
    if node.children.is_empty() {
        out.push_str(node.fields.get("text").map_or("", String::as_str));
    }
    for child in &node.children {
        append(child, out);
    }
}

/// The first child of `kind`.
#[must_use]
pub fn child<'n>(node: &'n SyntaxNode, kind: &str) -> Option<&'n SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// The children of `kind`, in source order.
pub fn children<'n>(node: &'n SyntaxNode, kind: &'n str) -> impl Iterator<Item = &'n SyntaxNode> {
    node.children.iter().filter(move |c| c.kind == kind)
}

/// Whether `node` has a token child spelled `token`.
#[must_use]
pub fn has_token(node: &SyntaxNode, token: &str) -> bool {
    node.children
        .iter()
        .any(|c| c.children.is_empty() && c.fields.get("text").is_some_and(|t| t == token))
}

/// The direct `identifier` child that names a declaration.
#[must_use]
pub fn name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, IDENTIFIER)
}

/// The text of the identifier a node names, or empty.
#[must_use]
pub fn name_text(node: &SyntaxNode) -> String {
    name(node).map(text).unwrap_or_default()
}

/// Follows single-child chains from `node` down to a node of `kind`.
#[must_use]
pub fn sole_descendant<'n>(node: &'n SyntaxNode, kind: &str) -> Option<&'n SyntaxNode> {
    let mut current = node;
    while current.kind != kind {
        let [only] = current.children.as_slice() else {
            return None;
        };
        current = only;
    }
    Some(current)
}

/// Whether `node` is an assignment: a target, an assignment operator and a value.
#[must_use]
pub fn is_assignment(node: &SyntaxNode) -> bool {
    node.kind == "expression"
        && node.children.len() == ASSIGNMENT_PARTS
        && node.children[1].kind == "assignment_operator"
}

/// The arguments of the first argument list among `parts`, in order.
#[must_use]
pub fn arguments_of(parts: &[SyntaxNode]) -> Vec<&SyntaxNode> {
    parts
        .iter()
        .find(|p| p.kind == "argument_list")
        .map(|list| children(list, "argument").collect())
        .unwrap_or_default()
}

/// Whether `inner` lies within `outer`.
#[must_use]
pub fn contains(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// The span from the start of `from` to the end of `to`.
#[must_use]
pub fn between(from: &Span, to: &Span) -> Span {
    Span::new(
        from.start_line(),
        from.start_column(),
        to.end_line(),
        to.end_column(),
        from.start_offset(),
        to.end_offset(),
    )
    .unwrap_or(*from)
}

/// The text of each token under `node`, in source order, without comments.
#[must_use]
pub fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    collect_tokens(node, &mut out);
    out
}

fn collect_tokens(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.kind == "comment" {
        return;
    }
    if node.children.is_empty() {
        out.extend(node.fields.get("text").cloned());
    }
    node.children.iter().for_each(|c| collect_tokens(c, out));
}

/// The attributes of a member declaration, as written and without the `Attribute` suffix.
#[must_use]
pub fn attribute_names(declaration: &SyntaxNode) -> Vec<String> {
    children(declaration, "attributes")
        .flat_map(|attributes| children(attributes, "attribute_section"))
        .flat_map(|section| child(section, "attribute_list").into_iter().flat_map(|list| children(list, "attribute")))
        .filter_map(|attribute| child(attribute, "attribute_name").map(text))
        .map(|written| written.strip_suffix("Attribute").filter(|rest| !rest.is_empty()).map_or(written.clone(), str::to_owned))
        .collect()
}

/// Every node of `kind` at or below `node`, in source order, nested ones included.
#[must_use]
pub fn descendants_of<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(next) = pending.pop() {
        if next.kind == kind {
            found.push(next);
        }
        pending.extend(next.children.iter().rev());
    }
    found
}
