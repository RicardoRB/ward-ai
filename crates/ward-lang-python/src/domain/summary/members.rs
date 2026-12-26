//! The methods, properties and attributes of a module, for the unused-member rules. Like vulture,
//! an attribute is any assigned `target.name`, in any scope, and every such store is a definition.
//!
//! shortcut: a method with any decorator except `staticmethod` or `classmethod` is left out, since
//! a decorator may register it; a tuple target such as `a.x, b.y = ...` defines no attribute.
//! Upgrade by reading each decorator's target and every target element.

use super::origins::{IMPORTED_PREFIX, Origins};
use crate::domain::exports::top_level_statements;
use crate::domain::flow::top_level_class_bases;
use crate::domain::syntax::{children, dotted_name, is_identifier, text, tokens};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{Symbol, SyntaxNode};

const METHOD: &str = "method";
const PROPERTY: &str = "property";
const PLAIN_DECORATORS: [&str; 2] = ["staticmethod", "classmethod"];
const PROPERTY_DECORATORS: [&str; 3] = ["property", "cached_property", "functools.cached_property"];
/// The `detail` of an attribute stored on an object that is not `self` or `cls`.
const FOREIGN: &str = "foreign";
const OWN_ROOTS: [&str; 2] = ["self", "cls"];
// The names that a base class of a library declares and the library reads or calls by name: the
// login protocol that a user class gets from the library's mixin.
const LOGIN_PROTOCOL: [&str; 4] = ["is_active", "is_authenticated", "is_anonymous", "get_id"];
const LIBRARY_BASES: [(&str, &[&str]); 6] = [
    ("flask_login.UserMixin", &LOGIN_PROTOCOL),
    ("flask_login.mixins.UserMixin", &LOGIN_PROTOCOL),
    ("flask_login.AnonymousUserMixin", &LOGIN_PROTOCOL),
    ("flask_login.mixins.AnonymousUserMixin", &LOGIN_PROTOCOL),
    ("flask_security.UserMixin", &LOGIN_PROTOCOL),
    ("flask_security.core.UserMixin", &LOGIN_PROTOCOL),
];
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
pub fn declared(tree: &SyntaxNode, origins: &Origins) -> Vec<Symbol> {
    let bases = top_level_class_bases(tree);
    let mut symbols: Vec<Symbol> = top_level_statements(tree)
        .into_iter()
        .filter(|statement| statement.kind == "classdef")
        .flat_map(|class| class_members(class, &bases, origins))
        .collect();
    symbols.extend(attributes(tree, origins));
    symbols
}

fn class_members(class: &SyntaxNode, bases: &HashMap<String, Vec<String>>, origins: &Origins) -> Vec<Symbol> {
    let declared_by_library = class_name(class)
        .map(|name| library_names(&name, bases, origins, &mut BTreeSet::new()))
        .unwrap_or_default();
    children(class, "block")
        .into_iter()
        .flat_map(top_level_statements)
        .filter_map(member)
        .filter(|symbol| !declared_by_library.contains(symbol.name.as_str()))
        .collect()
}

fn class_name(class: &SyntaxNode) -> Option<String> {
    children(class, "name").into_iter().next().map(dotted_name)
}

/// The names that a library base of the class `name` declares, through its bases in this module
/// as well; `seen` stops a cycle of bases.
fn library_names(
    name: &str,
    bases: &HashMap<String, Vec<String>>,
    origins: &Origins,
    seen: &mut BTreeSet<String>,
) -> BTreeSet<&'static str> {
    let mut names = BTreeSet::new();
    if !seen.insert(name.to_owned()) {
        return names;
    }
    for base in bases.get(name).into_iter().flatten() {
        let resolved = origins.resolve(base);
        for (library, declared) in LIBRARY_BASES {
            if resolved == library {
                names.extend(declared.iter().copied());
            }
        }
        names.extend(library_names(base, bases, origins, seen));
    }
    names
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
fn attributes(tree: &SyntaxNode, origins: &Origins) -> Vec<Symbol> {
    let mut found = Vec::new();
    collect_attributes(tree, origins, &mut found);
    found
}

fn collect_attributes(node: &SyntaxNode, origins: &Origins, found: &mut Vec<Symbol>) {
    if let Some(name) = stored_attribute(node) {
        let mut attribute = symbol(text(name).to_owned(), &node.children[0], "attribute");
        if let Some(root) = foreign_root(&node.children[0]) {
            attribute.detail = origins
                .module_of(&root)
                .map_or_else(|| FOREIGN.to_owned(), |module| format!("{IMPORTED_PREFIX}{module}"));
        } else if let Some(module) = held_module(&node.children[0], origins) {
            attribute.detail = format!("{IMPORTED_PREFIX}{module}");
        }
        found.push(attribute);
    }
    node.children
        .iter()
        .for_each(|child| collect_attributes(child, origins, found));
}

/// Whether `target` is a dotted path of plain names whose root is a name other than `self` or
/// `cls`, such as `conn.row_factory` or `g.db.row_factory`: the object may belong to a library
/// that reads the attribute itself, and without types the root's class is unknown. The result is
/// the root name.
fn foreign_root(target: &SyntaxNode) -> Option<String> {
    let words = tokens(target);
    let dotted = words.len() >= MIN_TARGET_TOKENS
        && words.iter().enumerate().all(|(at, word)| {
            if at % 2 == 1 { text(word) == "." } else { is_identifier(text(word)) }
        });
    (dotted && !OWN_ROOTS.contains(&text(words[0]))).then(|| text(words[0]).to_owned())
}

/// The module that supplies the object `self.holder` when `target` is `self.holder.name`: an
/// attribute of an object that a library built is read by the library, not by this project.
fn held_module(target: &SyntaxNode, origins: &Origins) -> Option<String> {
    let words = tokens(target);
    let [owner, first_dot, holder, last_dot, _] = words[..] else {
        return None;
    };
    (text(owner) == "self" && text(first_dot) == "." && text(last_dot) == ".")
        .then(|| origins.module_held_by(text(holder)))
        .flatten()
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
