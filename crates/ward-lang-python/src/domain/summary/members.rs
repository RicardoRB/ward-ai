//! The methods, properties and attributes of a module, for the unused-member rules. Like vulture,
//! an attribute is any assigned `target.name`, in any scope, and every such store is a definition.
//!
//! shortcut: a method with any decorator except `staticmethod` or `classmethod` is left out, since
//! a decorator may register it; a tuple target such as `a.x, b.y = ...` defines no attribute.
//! Upgrade by reading each decorator's target and every target element.

use crate::domain::exports::top_level_statements;
use crate::domain::syntax::{children, dotted_name, is_identifier, text, tokens};
use ward_analysis_api::domain::ir::{Symbol, SyntaxNode};

const METHOD: &str = "method";
const PROPERTY: &str = "property";
const PLAIN_DECORATORS: [&str; 2] = ["staticmethod", "classmethod"];
const PROPERTY_DECORATORS: [&str; 3] = ["property", "cached_property", "functools.cached_property"];
/// The `detail` of an attribute stored on an object that is not `self` or `cls`.
const FOREIGN: &str = "foreign";
const OWN_ROOTS: [&str; 2] = ["self", "cls"];
// A target such as a.name has at least a base name, a dot and the name.
const MIN_TARGET_TOKENS: usize = 3;

fn symbol(name: String, node: &SyntaxNode, kind: &str) -> Symbol {
    Symbol {
        name,
        span: node.span,
        kind: kind.to_owned(),
        detail: String::new(),
    }
}

/// The methods and properties of the top-level classes of `tree`, then every attribute that any
/// assignment in the module stores.
#[must_use]
pub fn declared(tree: &SyntaxNode) -> Vec<Symbol> {
    let mut symbols: Vec<Symbol> = top_level_statements(tree)
        .into_iter()
        .filter(|statement| statement.kind == "classdef")
        .flat_map(class_members)
        .collect();
    symbols.extend(attributes(tree));
    symbols
}

fn class_members(class: &SyntaxNode) -> Vec<Symbol> {
    children(class, "block")
        .into_iter()
        .flat_map(top_level_statements)
        .filter_map(member)
        .collect()
}

fn member(statement: &SyntaxNode) -> Option<Symbol> {
    let def = function(statement)?;
    let kind = method_kind(statement)?;
    let name = children(def, "name").into_iter().next().map(dotted_name)?;
    Some(symbol(name, def, kind))
}

/// The `def` of a statement that is a function or a decorated function, if it is one.
fn function(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match statement.kind.as_str() {
        "funcdef" => Some(statement),
        "decorated" => children(statement, "funcdef").into_iter().next(),
        _ => None,
    }
}

/// The kind of a method given its decorators, or none when a decorator may register it.
fn method_kind(statement: &SyntaxNode) -> Option<&'static str> {
    let decorators = decorators(statement);
    match decorators.as_slice() {
        [] => Some(METHOD),
        [one] if PLAIN_DECORATORS.contains(&one.as_str()) => Some(METHOD),
        [one] if PROPERTY_DECORATORS.contains(&one.as_str()) => Some(PROPERTY),
        _ => None,
    }
}

fn decorators(statement: &SyntaxNode) -> Vec<String> {
    let mut texts = Vec::new();
    for child in &statement.children {
        match child.kind.as_str() {
            "decorator" => texts.push(decorator_text(child)),
            "decorators" => texts.extend(child.children.iter().map(decorator_text)),
            _ => {}
        }
    }
    texts
}

/// The dotted name of a decorator, such as `functools.cached_property`; calls are cut.
fn decorator_text(decorator: &SyntaxNode) -> String {
    let mut joined = String::new();
    for token in tokens(decorator) {
        let value = text(token).trim();
        if value == "(" {
            break;
        }
        if !value.is_empty() && value != "@" {
            joined.push_str(value);
        }
    }
    joined
}

/// The attribute definitions of the module `tree`, one per store, in source order.
fn attributes(tree: &SyntaxNode) -> Vec<Symbol> {
    let mut found = Vec::new();
    collect_attributes(tree, &mut found);
    found
}

fn collect_attributes(node: &SyntaxNode, found: &mut Vec<Symbol>) {
    if let Some(name) = stored_attribute(node) {
        let mut attribute = symbol(text(name).to_owned(), &node.children[0], "attribute");
        if foreign_target(&node.children[0]) {
            attribute.detail = FOREIGN.to_owned();
        }
        found.push(attribute);
    }
    node.children
        .iter()
        .for_each(|child| collect_attributes(child, found));
}

/// Whether `target` is a dotted path of plain names whose root is a name other than `self` or
/// `cls`, such as `conn.row_factory` or `g.db.row_factory`: the object may belong to a library
/// that reads the attribute itself, and without types the root's class is unknown.
fn foreign_target(target: &SyntaxNode) -> bool {
    let words = tokens(target);
    let dotted = words.len() >= MIN_TARGET_TOKENS
        && words.iter().enumerate().all(|(at, word)| {
            if at % 2 == 1 { text(word) == "." } else { is_identifier(text(word)) }
        });
    dotted && !OWN_ROOTS.contains(&text(words[0]))
}

/// The name token of `node` when it is an assignment to a `target.name`.
#[must_use]
pub fn stored_attribute(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind != "expr_stmt" || node.children.len() < 2 || !is_assignment(&node.children[1]) {
        return None;
    }
    let target = tokens(&node.children[0]);
    if target.len() < MIN_TARGET_TOKENS {
        return None;
    }
    let name = target[target.len() - 1];
    let member = text(target[target.len() - 2]) == "." && is_identifier(text(name));
    member.then_some(name)
}

fn is_assignment(operator: &SyntaxNode) -> bool {
    text(operator) == "=" || operator.kind == "annassign" || operator.kind == "augassign"
}
