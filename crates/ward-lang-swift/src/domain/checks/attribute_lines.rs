//! Checks of the line an attribute sits on, compared with the declaration it marks.
use super::trees::{descendants, end_line, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Attributes a function or a type may keep on its line, by the usual convention of their frameworks.
const SAME_LINE_BY_CONVENTION: [&str; 2] = ["IBAction", "NSManaged"];

/// The attributes of one declaration and where they sit.
struct Placed<'a> {
    attributes: &'a SyntaxNode,
    on_declaration_line: bool,
    /// The line of the first word of the declaration after its attributes.
    line: usize,
    variable: bool,
}

fn marks_declaration(kind: &str) -> bool {
    kind != "import_declaration" && (kind.ends_with("_declaration") || kind.ends_with("_head"))
}

fn placed(root: &SyntaxNode) -> Vec<Placed<'_>> {
    let mut found = Vec::new();
    for node in all_nodes(root) {
        if !marks_declaration(&node.kind) {
            continue;
        }
        let Some(index) = node.children.iter().position(|part| part.kind == "attributes") else {
            continue;
        };
        let Some(first) = node.children.get(index + 1).and_then(|next| leaves(next).first().copied()) else {
            continue;
        };
        let attributes = &node.children[index];
        found.push(Placed {
            attributes,
            on_declaration_line: first.span.start_line() == end_line(attributes),
            line: first.span.start_line(),
            variable: matches!(node.kind.as_str(), "variable_declaration_head" | "variable_declaration" | "constant_declaration"),
        });
    }
    found
}

fn all_nodes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        out.push(node);
        stack.extend(node.children.iter());
    }
    out.sort_by_key(|node| node.span.start_offset());
    out
}

/// `swift-annotation-on-same-line`: an attribute on a line above the declaration it marks.
#[must_use]
pub fn annotation_on_same_line(root: &SyntaxNode) -> Vec<Span> {
    spans(placed(root).into_iter().filter(|place| !place.on_declaration_line))
}

/// `swift-attributes`: an attribute of a function or a type on the line of its declaration, or an
/// attribute of a variable on a line above it.
#[must_use]
pub fn attributes(root: &SyntaxNode) -> Vec<Span> {
    spans(placed(root).into_iter().filter(|place| {
        if place.variable {
            !place.on_declaration_line
        } else {
            place.on_declaration_line && !by_convention_on_line(place.attributes, place.line)
        }
    }))
}

/// Whether every attribute that shares the line of the declaration may do so by convention.
fn by_convention_on_line(attributes: &SyntaxNode, line: usize) -> bool {
    let names: Vec<&str> = descendants(attributes, "attribute")
        .into_iter()
        .filter(|attribute| end_line(attribute) == line)
        .filter_map(|attribute| descendants(attribute, "attribute_name").into_iter().next())
        .filter_map(|name| leaves(name).first().copied().and_then(token))
        .collect();
    !names.is_empty() && names.iter().all(|name| SAME_LINE_BY_CONVENTION.contains(name))
}

fn spans<'a>(places: impl Iterator<Item = Placed<'a>>) -> Vec<Span> {
    let mut found: Vec<Span> = places.map(|place| place.attributes.span).collect();
    found.sort_by_key(Span::start_offset);
    found.dedup();
    found
}
