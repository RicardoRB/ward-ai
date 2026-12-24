//! The shapes of statements, classes and bracketed text that several checks read.
use super::support::{Pattern, java_pattern};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const OPENERS: &str = "([{";
const CLOSERS: &str = ")]}";
static CLASS_NAME: Pattern = Pattern::new(|| java_pattern("^(?:async\\s*)?class\\s*(\\w+)"));

/// The statements directly in a block, as `simple_stmt` and `stmt` nodes.
#[must_use]
pub fn statements(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in &block.children {
        if child.kind == "simple_stmts" {
            out.extend(child.children.iter().filter(|c| c.kind == "simple_stmt"));
        } else if child.kind == "stmt" {
            out.push(child);
        }
    }
    out
}

/// The `if_stmt` that is the only statement of `block`.
#[must_use]
pub fn sole_if(block: &SyntaxNode) -> Option<&SyntaxNode> {
    let all = statements(block);
    if all.len() == 1 { as_if(all[0]) } else { None }
}

/// `statement` itself or the `if_stmt` it wraps through single-child nodes.
#[must_use]
pub fn as_if(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut node = statement;
    while node.kind != "if_stmt" && node.children.len() == 1 {
        node = &node.children[0];
    }
    (node.kind == "if_stmt").then_some(node)
}

/// Whether a direct token child of `node` is the `keyword`.
#[must_use]
pub fn has_keyword(node: &SyntaxNode, keyword: &str) -> bool {
    node.children
        .iter()
        .any(|c| c.children.is_empty() && c.fields.get("text").is_some_and(|own| own == keyword))
}

/// The direct `block` children of `node`.
#[must_use]
pub fn blocks(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|c| c.kind == "block").collect()
}

/// The name of the class a node of text `class_text` declares, or empty.
#[must_use]
pub fn class_name_of(class_text: &str) -> String {
    CLASS_NAME
        .captures(class_text)
        .map(|found| found.text(1).to_owned())
        .unwrap_or_default()
}

/// The text of the class `classdef` before its body: the text of a whole class is long, and a check
/// asks for its name or bases at each node of the body.
#[must_use]
pub fn class_head(classdef: &SyntaxNode) -> String {
    classdef.children.iter().take_while(|child| child.kind != "block").map(text).collect()
}

/// The name of the class `classdef` declares, or empty.
#[must_use]
pub fn class_name(classdef: &SyntaxNode) -> String {
    class_name_of(&class_head(classdef))
}

/// The name of the class whose body directly holds a node with these ancestors, or empty when a
/// function or lambda comes first.
#[must_use]
pub fn nearest_scope_class(ancestors: &[&SyntaxNode]) -> String {
    for ancestor in ancestors.iter().rev() {
        match ancestor.kind.as_str() {
            "classdef" => return class_name(ancestor),
            "funcdef" | "lambdef" => return String::new(),
            _ => {}
        }
    }
    String::new()
}

fn depth_change(c: char) -> i32 {
    if OPENERS.contains(c) {
        1
    } else if CLOSERS.contains(c) {
        -1
    } else {
        0
    }
}

/// The comma-separated parts of `arguments` that are not nested in brackets.
#[must_use]
pub fn top_level_arguments(arguments: &str) -> Vec<String> {
    if arguments.is_empty() {
        return Vec::new();
    }
    let (mut parts, mut current, mut depth) = (Vec::new(), String::new(), 0);
    for c in arguments.chars() {
        depth += depth_change(c);
        if c == ',' && depth == 0 {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts
}

/// The elements of a bracketed list text, without the outer brackets.
#[must_use]
pub fn elements(source: &str) -> Vec<String> {
    let trimmed = source.trim();
    let inner =
        if trimmed.len() >= 2 && trimmed.starts_with(['(', '[', '{']) && closes_at_end(trimmed) {
            &trimmed[1..trimmed.len() - 1]
        } else {
            trimmed
        };
    let (mut out, mut current, mut depth) = (Vec::new(), String::new(), 0);
    for c in inner.chars() {
        depth += depth_change(c);
        if c == ',' && depth == 0 {
            push_element(&mut out, &mut current);
        } else {
            current.push(c);
        }
    }
    push_element(&mut out, &mut current);
    out
}

fn push_element(out: &mut Vec<String>, current: &mut String) {
    if !current.trim().is_empty() {
        out.push(current.trim().to_owned());
    }
    current.clear();
}

fn closes_at_end(text: &str) -> bool {
    let mut depth = 0;
    for (index, c) in text.char_indices() {
        depth += depth_change(c);
        if depth == 0 && CLOSERS.contains(c) {
            return index == text.len() - 1;
        }
    }
    false
}

/// The index of the bracket that closes the one at `open` (a byte index), or `None`.
#[must_use]
pub fn matching_close(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (index, c) in text[open..].char_indices() {
        depth += depth_change(c);
        if depth == 0 {
            return Some(open + index);
        }
    }
    None
}
