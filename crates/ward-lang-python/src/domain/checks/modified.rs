//! A container that a loop changes while it iterates over it.
use crate::domain::syntax::METHOD_CALL_PARTS;
use super::bodies::{child, parameter_names};
use super::helpers::{bare_name, binding_targets, is_token, of_kinds, unwrap_any, values_of};
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_leaf, leaves, text, visits};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dict,
    List,
    Set,
}

impl Kind {
    fn methods(self) -> &'static [&'static str] {
        match self {
            Self::Dict => &["pop", "popitem", "update", "clear", "setdefault"],
            Self::List => &["append", "extend", "insert", "remove", "pop", "clear"],
            Self::Set => &["add", "discard", "remove", "pop", "clear", "update"],
        }
    }
}

fn starts_with(trailer: &SyntaxNode, token: &str) -> bool {
    trailer.kind == "trailer" && first_leaf(trailer).is_some_and(|l| text(l) == token)
}

// ---- the kind of a value ----

fn constructor_kind(name: &str) -> Option<Kind> {
    match name {
        "dict" => Some(Kind::Dict),
        "list" => Some(Kind::List),
        "set" => Some(Kind::Set),
        _ => None,
    }
}

fn literal_kind(atom: &SyntaxNode) -> Option<Kind> {
    let parts = &atom.children;
    if is_token(&parts[0], "[") {
        return Some(Kind::List);
    }
    if !is_token(&parts[0], "{") {
        return None;
    }
    let pairs = parts.len() == 2
        || parts[1]
            .children
            .iter()
            .any(|p| is_token(p, ":") || is_token(p, "**"));
    Some(if pairs { Kind::Dict } else { Kind::Set })
}

fn kind_of(value: &SyntaxNode) -> Option<Kind> {
    let node = unwrap_any(value);
    if node.kind == "atom" {
        return literal_kind(node);
    }
    let parts = &node.children;
    if node.kind == "atom_expr" && parts.len() == 2 && starts_with(&parts[1], "(") {
        return constructor_kind(&text(&parts[0]));
    }
    None
}

// ---- loop exits ----

fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == "for_stmt" || node.kind == "while_stmt"
}

fn statement_after<'t>(sequence: &'t SyntaxNode, current: &SyntaxNode) -> Option<&'t SyntaxNode> {
    let statements: Vec<&SyntaxNode> = sequence
        .children
        .iter()
        .filter(|n| n.kind == "stmt" || n.kind == "simple_stmt")
        .collect();
    let at = statements.iter().position(|s| std::ptr::eq(*s, current))?;
    statements.get(at + 1).copied()
}

fn exits(statement: &SyntaxNode, inner_loop: bool) -> bool {
    let first = first_leaf(statement).map(text).unwrap_or_default();
    matches!(first.as_str(), "return" | "raise") || (first == "break" && !inner_loop)
}

fn follows_exit(path: &[&SyntaxNode], node: &SyntaxNode) -> bool {
    let mut inner_loops = path.iter().filter(|s| is_loop(s)).count();
    let mut current = node;
    for parent in path.iter().rev() {
        if is_loop(current) {
            inner_loops = inner_loops.saturating_sub(1);
        }
        let sequence = matches!(parent.kind.as_str(), "block" | "simple_stmts");
        if let Some(next) = sequence.then(|| statement_after(parent, current)).flatten() {
            return exits(next, inner_loops > 0);
        }
        current = parent;
    }
    false
}

// ---- the check ----

fn is_indexed(node: &SyntaxNode, name: &str) -> bool {
    let parts = &node.children;
    node.kind == "atom_expr"
        && parts.len() == 2
        && text(&parts[0]) == name
        && starts_with(&parts[1], "[")
}

fn calls_mutator(atom_expr: &SyntaxNode, name: &str, kind: Kind) -> bool {
    let parts = &atom_expr.children;
    if parts.len() < METHOD_CALL_PARTS || text(&parts[0]) != name || parts[1].kind != "trailer" {
        return false;
    }
    let access = leaves(&parts[1]);
    access.len() == 2
        && text(access[0]) == "."
        && kind.methods().contains(&text(access[1]).as_str())
        && starts_with(&parts[2], "(")
}

fn mutates(node: &SyntaxNode, name: &str, kind: Kind) -> bool {
    match node.kind.as_str() {
        "atom_expr" => calls_mutator(node, name, kind),
        "del_stmt" => {
            kind != Kind::Set
                && visits(node, &|_| true)
                    .iter()
                    .any(|v| is_indexed(v.node, name))
        }
        "expr_stmt" => {
            kind == Kind::Dict
                && binding_targets(node)
                    .iter()
                    .any(|t| is_indexed(unwrap_any(t), name))
        }
        _ => false,
    }
}

fn changes<'t>(
    node: &'t SyntaxNode,
    path: &mut Vec<&'t SyntaxNode>,
    name: &str,
    kind: Kind,
) -> bool {
    if matches!(node.kind.as_str(), "funcdef" | "classdef" | "lambdef") {
        return false;
    }
    if mutates(node, name, kind) {
        return !follows_exit(path, node);
    }
    path.push(node);
    let mut found = false;
    for part in &node.children {
        found = found || changes(part, path, name, kind);
    }
    path.pop();
    found
}

fn is_kind(ancestors: &[&SyntaxNode], name: &str, kind: Kind) -> bool {
    let mut innermost = true;
    for (index, scope) in ancestors.iter().enumerate().rev() {
        let is_scope = index == 0 || matches!(scope.kind.as_str(), "funcdef" | "classdef");
        if is_scope && (innermost || scope.kind != "classdef") {
            innermost = false;
            let values = values_of(scope, name);
            if parameter_names(scope).contains(name) {
                return false;
            }
            if !values.is_empty() {
                return values.iter().any(|v| kind_of(v) == Some(kind));
            }
        }
    }
    false
}

fn modifies_iterated(visit: &ward_analysis_engine::domain::check::Visit<'_>, kind: Kind) -> bool {
    let parts = &visit.node.children;
    let Some(at) = parts.iter().position(|p| is_token(p, "in")) else {
        return false;
    };
    let (Some(iterated), Some(body)) = (parts.get(at + 1), child(visit.node, "block")) else {
        return false;
    };
    bare_name(iterated).is_some_and(|name| {
        is_kind(&visit.ancestors, &name, kind)
            && values_of(body, &name).is_empty()
            && changes(body, &mut Vec::new(), &name, kind)
    })
}

/// A `for` loop that adds to or removes from the container it iterates over; `None` when the
/// kind is unknown.
pub fn modified_iteration(kind: &str) -> Option<FindBoxed> {
    let kind = match kind {
        "dict" => Kind::Dict,
        "list" => Kind::List,
        "set" => Kind::Set,
        _ => return None,
    };
    Some(Box::new(move |root, _| {
        of_kinds(root, &["for_stmt"])
            .iter()
            .filter(|visit| modifies_iterated(visit, kind))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    }))
}
