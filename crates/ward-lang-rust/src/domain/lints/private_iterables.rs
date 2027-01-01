//! `IntoIterator` of a reference to a type that only the crate sees: an `iter` method that nothing calls would be dead
//! code there.
use super::declared_paths::Declared;
use crate::domain::trees::{child, find, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The implementations of the file whose type the file declares without `pub`.
pub fn private_iterables(root: &SyntaxNode) -> Vec<Span> {
    let types = Declared::of(root, &["structStruct", "tupleStruct", "enumeration", "union_"], &["traitImpl"]);
    let mut public = Vec::new();
    public_definitions(root, &mut public);
    let mut found = Vec::new();
    implementations(root, &mut found);
    found
        .into_iter()
        .filter(|block| {
            child(block, "type_")
                .and_then(|on| find(on, "typePath"))
                .map(|path| text(path).split('<').next().unwrap_or_default().to_owned())
                .and_then(|name| types.resolve(&name, block.span))
                .is_some_and(|definition| !public.contains(&definition.span))
        })
        .map(|block| block.span)
        .collect()
}

fn implementations<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "traitImpl" {
        found.push(node);
    }
    node.children.iter().for_each(|c| implementations(c, found));
}

/// The places of the definitions at or below `node` that are `pub`.
fn public_definitions(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "visItem" && child(node, "visibility").is_some_and(|v| text(v) == "pub") {
        found.extend(node.children.iter().flat_map(|c| std::iter::once(c).chain(&c.children)).map(|d| d.span));
    }
    node.children.iter().for_each(|c| public_definitions(c, found));
}
