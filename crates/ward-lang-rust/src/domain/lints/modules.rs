//! Module declarations that load one file more than once.
use super::Found;
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Every `mod name;` that repeats the `#[path = "..."]` of an earlier one in the same scope.
pub(crate) fn duplicate_mod(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(scope: &SyntaxNode, found: &mut Vec<Found>) {
    let mut seen: Vec<String> = Vec::new();
    for item in scope.children_of("item") {
        let Some(path) = loaded_path(item) else { continue };
        if seen.contains(&path) {
            found.push(Found::sure(item.span));
        } else {
            seen.push(path);
        }
    }
    scope.children.iter().for_each(|node| visit(node, found));
}

/// The file a `mod name;` item names with its path attribute.
fn loaded_path(item: &SyntaxNode) -> Option<String> {
    let module = item.child("visItem")?.child("module")?;
    module.child("';'")?;
    item.children_of("outerAttribute").find_map(|attribute| {
        let attr = attribute.child("attr")?;
        let name = attr.child("simplePath")?.find_kind("identifier").map(text)?;
        if name != "path" {
            return None;
        }
        attr.child("attrInput")?.find_kind("STRING_LITERAL").map(text)
    })
}
