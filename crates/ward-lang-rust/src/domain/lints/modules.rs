//! Module declarations that load one file more than once.
use super::Found;
use crate::domain::trees::{child, children, find, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Every `mod name;` that repeats the `#[path = "..."]` of an earlier one in the same scope.
pub(super) fn duplicate_mod(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(scope: &SyntaxNode, found: &mut Vec<Found>) {
    let mut seen: Vec<String> = Vec::new();
    for item in children(scope, "item") {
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
    let module = child(child(item, "visItem")?, "module")?;
    child(module, "';'")?;
    children(item, "outerAttribute").find_map(|attribute| {
        let attr = child(attribute, "attr")?;
        let name = find(child(attr, "simplePath")?, "identifier").map(text)?;
        if name != "path" {
            return None;
        }
        find(child(attr, "attrInput")?, "STRING_LITERAL").map(text)
    })
}
