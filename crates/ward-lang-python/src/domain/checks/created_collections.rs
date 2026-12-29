//! Whether the collection a loop fills is one that the scope holding the loop creates itself. A
//! comprehension replaces the collection, so a parameter, the attribute of another object or a
//! name that holds what a call returned cannot be written as one.
use super::bodies::{SCOPES, own_scope, parameter_names};
use super::helpers::{bare_name, binding_targets, binding_value, unwrap_any};
use super::local_bindings::{other_target, unpacks_into};
use super::statement_readers::{core, is_token, method_call};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text};

/// The kind of collection a comprehension would build.
#[derive(Clone, Copy)]
pub(super) enum Collection {
    List,
    Dict,
}

/// Compound statements whose own bindings reach the next pass, or a handler, of the loop inside.
const REPEATING: [&str; 3] = ["for_stmt", "while_stmt", "try_stmt"];

/// Whether every binding of `name` that reaches `loop_node` creates a `wanted` collection in the
/// function, class or module body holding the loop. `ancestors` are root first.
pub(super) fn created_here(ancestors: &[&SyntaxNode], loop_node: &SyntaxNode, name: &str, wanted: Collection) -> bool {
    let start = ancestors.iter().rposition(|a| SCOPES.contains(&a.kind.as_str())).unwrap_or(0);
    let Some(scope) = ancestors.get(start) else { return false };
    if declared_elsewhere(scope, name) {
        return false;
    }
    let search = Search { name, wanted };
    search.walk_back(&ancestors[start..], loop_node).unwrap_or_else(|| {
        let parameter = scope.kind == "funcdef" && parameter_names(scope).contains(name);
        !parameter && search.creates_before(&ancestors[start..], loop_node)
    })
}

fn declared_elsewhere(scope: &SyntaxNode, name: &str) -> bool {
    own_scope(scope, &["global_stmt", "nonlocal_stmt"]).into_iter().any(|statement| leaves(statement).into_iter().any(|leaf| text(leaf) == name))
}

struct Search<'n> {
    name: &'n str,
    wanted: Collection,
}

impl Search<'_> {
    /// Walks from the loop up to the scope. `Some` once the answer is known: the nearest statement
    /// that binds the name directly decided it, or a binding that is no creation was met.
    fn walk_back(&self, chain: &[&SyntaxNode], loop_node: &SyntaxNode) -> Option<bool> {
        let mut inner = loop_node;
        for &parent in chain.iter().rev() {
            if self.spoils(parent) {
                return Some(false);
            }
            for statement in preceding(parent, inner) {
                if let Some(answer) = self.direct(statement) {
                    return Some(answer);
                }
                if self.bindings(statement).contains(&false) {
                    return Some(false);
                }
            }
            inner = parent;
        }
        None
    }

    /// Whether the enclosing statement binds the name to something else on the way to the loop.
    fn spoils(&self, enclosing: &SyntaxNode) -> bool {
        let kind = enclosing.kind.as_str();
        if REPEATING.contains(&kind) {
            return self.bindings(enclosing).contains(&false);
        }
        kind == "with_stmt" && enclosing.children.iter().filter(|c| c.kind == "with_item").any(|item| self.bindings(item).contains(&false))
    }

    /// The answer of a statement that assigns the name itself, in no branch or loop.
    fn direct(&self, statement: &SyntaxNode) -> Option<bool> {
        let node = core(statement);
        if node.kind != "expr_stmt" || !binding_targets(node).into_iter().any(|target| bare_name(target).as_deref() == Some(self.name)) {
            return None;
        }
        Some(self.creates(binding_value(node)))
    }

    /// Whether a compound statement before the loop creates the collection in one of its branches.
    fn creates_before(&self, chain: &[&SyntaxNode], loop_node: &SyntaxNode) -> bool {
        let mut inner = loop_node;
        chain.iter().rev().any(|&parent| {
            let found = preceding(parent, inner).into_iter().any(|statement| self.bindings(statement).contains(&true));
            inner = parent;
            found
        })
    }

    /// For each binding of the name inside `node`, whether it creates the collection.
    fn bindings(&self, node: &SyntaxNode) -> Vec<bool> {
        let mut found = Vec::new();
        self.collect(node, &mut found);
        found
    }

    fn collect(&self, node: &SyntaxNode, found: &mut Vec<bool>) {
        match node.kind.as_str() {
            "funcdef" | "classdef" => {
                if node.children.get(1).is_some_and(|name| text(name) == self.name) {
                    found.push(false);
                }
                return;
            }
            "lambdef" | "sync_comp_for" => return,
            "expr_stmt" => self.assignment(node, found),
            "for_stmt" | "with_item" | "except_clause" | "namedexpr_test" | "import_name" | "import_from" => {
                if other_target(node).is_some_and(|target| self.names(target)) {
                    found.push(false);
                }
            }
            _ => {}
        }
        node.children.iter().for_each(|child| self.collect(child, found));
    }

    fn assignment(&self, statement: &SyntaxNode, found: &mut Vec<bool>) {
        for target in binding_targets(statement) {
            if bare_name(target).as_deref() == Some(self.name) {
                found.push(self.creates(binding_value(statement)));
            } else if unpacks_into(target, self.name) {
                found.push(false);
            }
        }
    }

    fn names(&self, target: &SyntaxNode) -> bool {
        leaves(target).into_iter().any(|leaf| leaf.kind == "NAME" && text(leaf) == self.name)
    }

    /// A display, a comprehension or a call of the builtin type.
    fn creates(&self, value: &SyntaxNode) -> bool {
        let value = unwrap_any(value);
        let builtin = match self.wanted {
            Collection::List => "list",
            Collection::Dict => "dict",
        };
        if value.kind == "atom_expr" {
            return value.children.len() == 2 && value.children.first().and_then(bare_name).as_deref() == Some(builtin) && is_call(&value.children[1]);
        }
        let opened = value.children.first();
        match self.wanted {
            Collection::List => value.kind == "atom" && opened.is_some_and(|open| is_token(open, "[")),
            Collection::Dict => value.kind == "atom" && opened.is_some_and(|open| is_token(open, "{")) && keyed_display(value),
        }
    }
}

fn is_call(trailer: &SyntaxNode) -> bool {
    trailer.kind == "trailer" && trailer.children.first().is_some_and(|open| is_token(open, "("))
}

/// `{}`, `{key: value}`, `{**other}` or a dictionary comprehension, not a set.
fn keyed_display(atom: &SyntaxNode) -> bool {
    match atom.children.as_slice() {
        [_, _] => true,
        [_, inner, _] => inner.children.iter().any(|part| is_token(part, ":") || is_token(part, "**")),
        _ => false,
    }
}

/// The statements of `parent` before the one that holds `child`, the nearest first. Empty when
/// `parent` is no statement list.
fn preceding<'t>(parent: &'t SyntaxNode, child: &SyntaxNode) -> Vec<&'t SyntaxNode> {
    if parent.kind != "block" && parent.kind != "file_input" {
        return Vec::new();
    }
    let at = parent.children.iter().position(|statement| std::ptr::eq(statement, child)).unwrap_or(0);
    parent.children[..at]
        .iter()
        .rev()
        .flat_map(|statement| match statement.kind.as_str() {
            "simple_stmts" => statement.children.iter().rev().filter(|c| c.kind == "simple_stmt").collect(),
            "stmt" => vec![statement],
            _ => Vec::new(),
        })
        .collect()
}

/// The bare name whose `.append` a statement calls.
pub(super) fn appended_to(statement: &SyntaxNode) -> Option<String> {
    let call = method_call(statement)?;
    let [receiver] = call.receiver.as_slice() else { return None };
    bare_name(receiver)
}
