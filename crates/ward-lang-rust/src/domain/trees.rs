//! Reads over the syntax tree of a Rust file that the checks, the scopes and the lowering share.
use ward_analysis_api::domain::ir::SyntaxNode;

/// The direct children of `node` with `kind`, in source order.
pub fn children<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children.iter().filter(move |child| child.kind == kind)
}

/// The first direct child of `node` with `kind`.
#[must_use]
pub fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The first node of `kind` at or below `node`.
#[must_use]
pub fn find<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, kind))
}

/// The outermost nodes of `kind` at or below `node`, in source order.
#[must_use]
pub fn all<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    collect(node, kind, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    } else {
        node.children.iter().for_each(|child| collect(child, kind, found));
    }
}

/// Whether `node` is a leaf of `kind`, such as `'='`.
#[must_use]
pub fn is_token(node: &SyntaxNode, kind: &str) -> bool {
    node.children.is_empty() && node.kind == kind
}

/// The first leaf of `kind` at or below `node`.
#[must_use]
pub fn leaf<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if is_token(node, kind) {
        return Some(node);
    }
    node.children.iter().find_map(|child| leaf(child, kind))
}

/// How many leaves of `kind` below `node` spell `spelling`.
#[must_use]
pub fn count_tokens(node: &SyntaxNode, kind: &str, spelling: &str) -> usize {
    let own = usize::from(is_token(node, kind) && text(node) == spelling);
    own + node
        .children
        .iter()
        .map(|child| count_tokens(child, kind, spelling))
        .sum::<usize>()
}

/// Appends every leaf below `node` to `found`, in source order.
pub fn leaves<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        found.push(node);
    }
    node.children.iter().for_each(|child| leaves(child, found));
}

/// The source text of the leaves under `node`, joined.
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
    node.children.iter().for_each(|child| append(child, out));
}

/// The name an `identifier` node spells, without the `r#` of a raw identifier.
#[must_use]
pub fn name(identifier: &SyntaxNode) -> String {
    let text = text(identifier);
    text.strip_prefix("r#").map_or_else(|| text.clone(), str::to_owned)
}

/// Whether `member` is test code: marked `#[test]` or `#[cfg(test...)]`.
#[must_use]
pub fn test_code(member: &SyntaxNode) -> bool {
    children(member, "outerAttribute").any(|attribute| {
        let spelled = text(attribute);
        spelled.starts_with("#[cfg(test") || spelled == "#[test]"
    })
}

/// A module without the `pub` keyword, whose items cannot be reached from outside.
#[must_use]
pub fn private_module(member: &SyntaxNode) -> bool {
    child(member, "visItem").is_some_and(|visible| {
        child(visible, "module").is_some() && child(visible, "visibility").is_none_or(|vis| text(vis) != "pub")
    })
}

/// The function that `member` declares with the `pub` keyword.
#[must_use]
pub fn public_function(member: &SyntaxNode) -> Option<&SyntaxNode> {
    let (visibility, function) = match child(member, "visItem") {
        Some(visible) => (child(visible, "visibility")?, child(visible, "function_")?),
        None => (child(member, "visibility")?, child(member, "function_")?),
    };
    (text(visibility) == "pub").then_some(function)
}
