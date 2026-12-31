//! A function that returns a type of the file marked `#[must_use]`: the value cannot be dropped unnoticed already.
use super::declared_paths::Declared;
use crate::domain::trees::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The items and members of the file whose return type is such a type.
pub fn must_use_returns(root: &SyntaxNode) -> Vec<Span> {
    let types = Declared::of(root, &["structStruct", "tupleStruct", "enumeration", "union_"], &["item", "associatedItem"]);
    let mut marked = Vec::new();
    marked_definitions(root, &mut marked);
    let mut found = Vec::new();
    visit(root, &types, &marked, &mut found);
    found
}

/// The places of the definitions below `node` that `#[must_use]` marks.
fn marked_definitions(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "item"
        && children(node, "outerAttribute").any(|a| text(a).starts_with("#[must_use"))
        && let Some(visible) = child(node, "visItem")
    {
        found.extend(visible.children.iter().flat_map(|c| std::iter::once(c).chain(&c.children)).map(|d| d.span));
    }
    node.children.iter().for_each(|c| marked_definitions(c, found));
}

fn visit(node: &SyntaxNode, types: &Declared<'_>, marked: &[Span], found: &mut Vec<Span>) {
    if matches!(node.kind.as_str(), "item" | "associatedItem") {
        let function =
            child(node, "function_").or_else(|| child(node, "visItem").and_then(|v| child(v, "function_")));
        let returned = function.and_then(|f| child(f, "functionReturnType")).map(text);
        let named = returned.and_then(|written| {
            let name = written.trim_start_matches("->").split('<').next().unwrap_or_default().to_owned();
            types.resolve(&name, node.span)
        });
        if named.is_some_and(|definition| marked.contains(&definition.span)) {
            found.push(node.span);
        }
    }
    node.children.iter().for_each(|c| visit(c, types, marked, found));
}
