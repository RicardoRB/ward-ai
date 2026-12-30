//! A function that returns a type of the file marked `#[must_use]`: the value cannot be dropped unnoticed already.
use crate::domain::trees::{all, child, children, find, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The items and members of the file whose return type is such a type.
pub fn must_use_returns(root: &SyntaxNode) -> Vec<Span> {
    let marked: BTreeSet<String> = all_items(root)
        .into_iter()
        .filter(|item| children(item, "outerAttribute").any(|a| text(a).starts_with("#[must_use")))
        .filter_map(|item| {
            let visible = child(item, "visItem")?;
            let definition = ["struct_", "enumeration", "union_"].iter().find_map(|kind| child(visible, kind))?;
            find(definition, "identifier").map(text)
        })
        .collect();
    let mut found = Vec::new();
    visit(root, &marked, &mut found);
    found
}

fn all_items(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = all(root, "item");
    found.extend(all(root, "module").into_iter().flat_map(all_items_below));
    found
}

fn all_items_below(module: &SyntaxNode) -> Vec<&SyntaxNode> {
    module.children.iter().flat_map(all_items).collect()
}

fn visit(node: &SyntaxNode, marked: &BTreeSet<String>, found: &mut Vec<Span>) {
    if matches!(node.kind.as_str(), "item" | "associatedItem") && returns_marked(node, marked) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, marked, found));
}

fn returns_marked(member: &SyntaxNode, marked: &BTreeSet<String>) -> bool {
    let function = child(member, "function_").or_else(|| child(member, "visItem").and_then(|v| child(v, "function_")));
    function.and_then(|f| child(f, "functionReturnType")).is_some_and(|returned| {
        let written = text(returned);
        let name = written.trim_start_matches("->").split('<').next().unwrap_or_default();
        marked.contains(name)
    })
}
