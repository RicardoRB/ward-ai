//! A nested class that reaches a private field or method of the class around it by its simple
//! name. Before Java 11 the compiler adds a synthetic accessor method for every such access, so the
//! access is slower and the class has methods nobody wrote; Java 11 nest mates make that
//! accessor unnecessary, so the rule is for targets up to Java 10.
//!
//! The name is matched, not resolved: a name the nested class declares itself (a field, method,
//! parameter or local variable) is left out, a `static final` field is left out because its value is
//! inlined when it is a constant, and a class with a superclass is left out because it could inherit
//! the name.
use crate::domain::checks::jnodes::{field_names, holder_modifiers, members_of, name};
use crate::domain::checks::members::{CLASS_BODY, FIELD, METHOD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPES: [&str; 5] = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration", "classCreatorRest"];
const NESTED: [&str; 2] = ["classDeclaration", "classCreatorRest"];
const EXPRESSION: &str = "expression";

/// The finder of the `private-outer-access` check.
pub fn private_outer_access() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| NESTED.contains(&kind))
            .iter()
            .filter(|visit| !visit.node.children.iter().any(|c| c.kind == "'extends'"))
            .filter_map(|visit| {
                let outer = visit.ancestors.iter().rev().find(|node| TYPES.contains(&node.kind.as_str()))?;
                let body = visit.node.children.iter().find(|c| c.kind == CLASS_BODY)?;
                Some(accesses(outer, body))
            })
            .flatten()
            .collect()
    })
}

fn accesses(outer: &SyntaxNode, body: &SyntaxNode) -> Vec<Hit> {
    let private = private_names(outer);
    let own = declared_names(body);
    all_descendants(body)
        .into_iter()
        .filter(|node| node.kind == EXPRESSION)
        .filter_map(|node| used_name(node).filter(|used| private.contains(used) && !own.contains(used)).map(|_| Hit::at(node.span)))
        .collect()
}

/// The simple name an expression is, as a variable or as a call with no qualifier.
fn used_name(node: &SyntaxNode) -> Option<String> {
    let [only] = node.children.as_slice() else {
        return None;
    };
    if only.kind == "methodCall" {
        return only.children.first().filter(|first| first.kind == "identifier").map(text);
    }
    let written = text(node);
    (!written.is_empty() && written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')).then_some(written)
}

fn private_names(outer: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for member in members_of(outer) {
        let modifiers = holder_modifiers(member.holder);
        if !modifiers.iter().any(|m| m == "private") {
            continue;
        }
        if member.node.kind == FIELD && !(modifiers.iter().any(|m| m == "static") && modifiers.iter().any(|m| m == "final")) {
            names.extend(field_names(member.node));
        } else if member.node.kind == METHOD {
            names.insert(name(member.node));
        }
    }
    names
}

/// Everything the nested class declares itself, at any depth: fields, locals, parameters, methods.
fn declared_names(body: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for node in all_descendants(body) {
        match node.kind.as_str() {
            "variableDeclaratorId" => names.insert(text(node)),
            "methodDeclaration" => names.insert(name(node)),
            _ => false,
        };
    }
    names
}
