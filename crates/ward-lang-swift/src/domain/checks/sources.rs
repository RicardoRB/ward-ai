//! Checks of how a whole file is written: its name, its line endings and the end of its text.
use super::trees::{child, descendants, end_line, leaves, token};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

/// A span of one position of the file.
fn point(line: usize, column: usize, offset: usize) -> Option<Span> {
    Span::new(line, column, line, column, offset, offset).ok()
}

/// `swift-newline-at-end-of-file`: a file whose last line has no line ending.
#[must_use]
pub fn newline_at_end_of_file(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let text = unit.text();
    if text.is_empty() || text.ends_with(['\n', '\r']) {
        return Vec::new();
    }
    let line = text.matches('\n').count() + 1;
    let last = text.rsplit('\n').next().unwrap_or_default();
    let offset = text.chars().count();
    point(line, last.chars().count() + 1, offset).into_iter().collect()
}

/// `swift-line-ending`: the first line that ends with a carriage return before its line feed.
#[must_use]
pub fn line_ending(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let text = unit.text();
    let Some(position) = text.find("\r\n") else {
        return Vec::new();
    };
    let before = &text[..position];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
    point(line, column, before.chars().count()).into_iter().collect()
}

/// `swift-file-name-no-space`: a file whose name holds a space.
#[must_use]
pub fn file_name_no_space(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    let name = unit.path().rsplit('/').next().unwrap_or_default();
    if name.contains(' ') { point(1, 1, 0).into_iter().collect() } else { Vec::new() }
}

/// `swift-array-trailing-comma`: the last element of an array literal that closes on a later line
/// than the element ends, with no comma after it.
#[must_use]
pub fn array_trailing_comma(root: &SyntaxNode) -> Vec<Span> {
    let literals = std::iter::once(root).filter(|node| node.kind == "array_literal").chain(descendants(root, "array_literal"));
    literals.filter_map(missing_comma).collect()
}

fn missing_comma(literal: &SyntaxNode) -> Option<Span> {
    let mut items = child(literal, "array_literal_items")?;
    while let Some(rest) = child(items, "array_literal_items") {
        items = rest;
    }
    let last = child(items, "array_literal_item")?;
    let closing = literal.children.last().filter(|part| token(part) == Some("]"))?;
    let comma = leaves(items).last().is_some_and(|leaf| token(leaf) == Some(","));
    (!comma && closing.span.start_line() > end_line(last)).then_some(last.span)
}

/// Declarations a file may be named after.
pub(super) const NAMED: [&str; 7] = [
    "class_declaration",
    "struct_declaration",
    "enum_declaration",
    "protocol_declaration",
    "extension_declaration",
    "typealias_declaration",
    "actor_declaration",
];

/// `swift-file-name`: a file that declares types at its top level, none of them named like the
/// file; the part of the name after a `+` names an extension and is ignored. The value is the
/// message: a file of only extensions is told it declares no type and which types it extends.
#[must_use]
pub fn file_name(root: &SyntaxNode, unit: &SourceUnit) -> Vec<(Span, String)> {
    let name = unit.path().rsplit('/').next().unwrap_or_default();
    let stem = name.strip_suffix(".swift").unwrap_or(name);
    let wanted = stem.split('+').next().unwrap_or(stem);
    let declared = declared_names(root);
    let exempt = matches!(wanted, "main" | "LinuxMain" | "Package");
    if declared.is_empty() || exempt || declared.iter().any(|declared| declared.name == wanted) || (wanted.contains('.') && declares_nested(root, wanted)) {
        return Vec::new();
    }
    let extended: Vec<&str> = declared.iter().filter(|d| d.extension).map(|d| d.name.as_str()).collect();
    let text = if extended.len() == declared.len() {
        format!("it declares no type, only extensions of {}; name the file after the extended type", extended.join(", "))
    } else {
        "no type it declares at its top level is named like the file".to_owned()
    };
    point(1, 1, 0).into_iter().map(|span| (span, text.clone())).collect()
}

/// Whether a type nested in a declaration has the dotted name `wanted`, as `Outer.Inner` in an
/// extension of `Outer`.
fn declares_nested(root: &SyntaxNode, wanted: &str) -> bool {
    NAMED.iter().flat_map(|kind| descendants(root, kind)).any(|declaration| {
        let Some(name) = declared_name(declaration) else { return false };
        wanted.strip_suffix(&name).and_then(|outer| outer.strip_suffix('.')).is_some_and(|outer| {
            NAMED.iter().flat_map(|kind| descendants(root, kind)).any(|holder| {
                declared_name(holder).as_deref() == Some(outer)
                    && holder.span.start_offset() < declaration.span.start_offset()
                    && declaration.span.end_offset() <= holder.span.end_offset()
            })
        })
    })
}

/// A top-level declaration a file may be named after.
struct Declared {
    name: String,
    extension: bool,
}

fn declared_names(root: &SyntaxNode) -> Vec<Declared> {
    let mut names = Vec::new();
    collect_names(root, &mut names);
    names
}

fn collect_names(node: &SyntaxNode, names: &mut Vec<Declared>) {
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => {
                let declaration = child(part, "declaration").and_then(|d| d.children.first()).filter(|d| NAMED.contains(&d.kind.as_str()));
                names.extend(declaration.and_then(|d| declared_name(d).map(|name| Declared { name, extension: d.kind == "extension_declaration" })));
                collect_names(part, names);
            }
            "statements" | "statements_impl" | "compiler_control_statement" | "conditional_compilation_block" | "if_directive_clause" | "elseif_directive_clauses" | "elseif_directive_clause" | "else_directive_clause" => collect_names(part, names),
            _ => {}
        }
    }
}

pub(super) fn declared_name(declaration: &SyntaxNode) -> Option<String> {
    let name = ["class_name", "struct_name", "enum_name", "protocol_name", "typealias_name", "actor_name", "type_identifier"]
        .into_iter()
        .find_map(|kind| child(declaration, kind))?;
    Some(leaves(name).iter().filter_map(|leaf| token(leaf)).collect())
}
