//! `swift-file-types-order`: the top-level types of a file out of the order supporting types, main
//! type, extensions, preview providers, library content providers.
use super::sources::{NAMED, declared_name};
use super::trees::{child, descendants, leaves, token};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

const SUPPORTING: u8 = 0;
const MAIN: u8 = 1;
const EXTENSION: u8 = 2;
const PREVIEW: u8 = 3;
const LIBRARY: u8 = 4;

/// The declarations that come after a later group, when the file declares its main type: the type
/// named like the file. A file without one is left alone.
#[must_use]
pub fn file_types_order(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let name = unit.path().rsplit('/').next().unwrap_or_default();
    let stem = name.strip_suffix(".swift").unwrap_or(name);
    let declarations = top_level(root);
    let has_main = declarations.iter().any(|d| d.kind != "extension_declaration" && d.kind != "typealias_declaration" && declared_name(d).as_deref() == Some(stem));
    if !has_main {
        return Vec::new();
    }
    let mut highest = 0;
    let mut found = Vec::new();
    for declaration in declarations {
        let Some(rank) = rank(declaration, stem) else { continue };
        if rank < highest {
            found.push(declaration.span);
        }
        highest = highest.max(rank);
    }
    found
}

fn top_level(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.extend(child(part, "declaration").and_then(|d| d.children.first()).filter(|d| NAMED.contains(&d.kind.as_str()))),
            "statements" | "statements_impl" => collect(part, found),
            _ => {}
        }
    }
}

fn rank(declaration: &SyntaxNode, stem: &str) -> Option<u8> {
    match declaration.kind.as_str() {
        "typealias_declaration" => None,
        "extension_declaration" => Some(EXTENSION),
        _ => {
            let inherited: Vec<&str> = child(declaration, "type_inheritance_clause").into_iter().flat_map(|c| descendants(c, "type_inheritance_item")).flat_map(leaves).filter_map(token).collect();
            Some(if inherited.contains(&"PreviewProvider") {
                PREVIEW
            } else if inherited.contains(&"LibraryContentProvider") {
                LIBRARY
            } else if declared_name(declaration).as_deref() == Some(stem) {
                MAIN
            } else {
                SUPPORTING
            })
        }
    }
}
