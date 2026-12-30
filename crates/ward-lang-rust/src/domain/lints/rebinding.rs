//! `let x = x;` in an inner block, which moves a value there so that it is dropped when the block ends. Only a value
//! that the file shows to be `Copy` has nothing to drop.
use crate::domain::trees::{all, child, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const PRIMITIVES: [&str; 16] = [
    "bool", "char", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32",
    "f64",
];

/// What the blocks around a place bind.
#[derive(Default, Clone)]
struct Bound {
    /// The names that belong to the nearest block: its own `let`s, and the patterns of what it is the body of.
    own: BTreeSet<String>,
    /// Whether each name in sight is shown to be `Copy`.
    copy: BTreeMap<String, bool>,
}

/// The rebindings of the file that move a value into an inner block.
pub fn moves_into_blocks(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut Bound::default(), &mut BTreeSet::new(), &mut found);
    found
}

/// `pending` holds the names of the patterns whose body is the next block below.
fn visit(node: &SyntaxNode, bound: &mut Bound, pending: &mut BTreeSet<String>, found: &mut Vec<Span>) {
    if node.kind == "blockExpression" {
        let mut inner = bound.clone();
        inner.own = std::mem::take(pending);
        node.children.iter().for_each(|c| visit(c, &mut inner, pending, found));
        return;
    }
    if node.kind == "function_" {
        *bound = Bound::default();
    }
    if node.kind == "letStatement" {
        bind_let(node, bound, pending, found);
        return;
    }
    for one in &node.children {
        if matches!(one.kind.as_str(), "functionParameters" | "closureParameters" | "pattern" | "matchArm") {
            names_of(one, bound, pending);
        }
        visit(one, bound, pending, found);
    }
}

fn bind_let(node: &SyntaxNode, bound: &mut Bound, pending: &mut BTreeSet<String>, found: &mut Vec<Span>) {
    node.children.iter().filter(|c| c.kind == "expression").for_each(|c| visit(c, bound, pending, found));
    let Some(pattern) = child(node, "patternNoTopAlt") else { return };
    let names: Vec<String> = all(pattern, "identifierPattern").iter().filter_map(|p| name_of(p)).collect();
    let value = child(node, "expression").map(text).unwrap_or_default();
    if let [name] = names.as_slice()
        && *name == value
    {
        let copy = bound.copy.get(name).copied().unwrap_or(false);
        if !bound.own.contains(name) && !copy {
            found.push(node.span);
        }
        bound.own.insert(name.clone());
        return;
    }
    let copy = child(node, "type_").map(|t| is_copy(&text(t))).unwrap_or_else(|| is_literal(&value));
    for name in names {
        bound.own.insert(name.clone());
        bound.copy.insert(name, copy);
    }
}

/// Adds the names that a parameter list or pattern binds, a typed parameter with what its type says.
fn names_of(node: &SyntaxNode, bound: &mut Bound, pending: &mut BTreeSet<String>) {
    for parameter in all(node, "functionParam") {
        let copy = child(parameter, "functionParamPattern")
            .and_then(|p| child(p, "type_"))
            .is_some_and(|t| is_copy(&text(t)));
        for pattern in all(parameter, "identifierPattern") {
            if let Some(name) = name_of(pattern) {
                bound.copy.insert(name, copy);
            }
        }
    }
    pending.extend(all(node, "identifierPattern").iter().filter_map(|p| name_of(p)));
}

fn name_of(pattern: &SyntaxNode) -> Option<String> {
    child(pattern, "identifier").map(text)
}

fn is_copy(written: &str) -> bool {
    PRIMITIVES.contains(&written) || (written.starts_with('&') && !written.starts_with("&mut"))
}

fn is_literal(value: &str) -> bool {
    value == "true" || value == "false" || value.starts_with(|c: char| c.is_ascii_digit() || c == '\'')
}
