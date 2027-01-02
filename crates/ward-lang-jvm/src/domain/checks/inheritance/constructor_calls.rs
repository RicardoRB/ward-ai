//! A call, from a constructor or a listed method, of an overridable method of the same class on
//! this object. Calls inside lambdas and nested class bodies are left out.
use crate::domain::checks::jnodes::{holder_modifiers, members_of, modifiers, name, parameter_types};
use crate::domain::checks::members::{CONSTRUCTOR, METHOD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const METHOD_CALL: &str = "methodCall";
const EXPRESSION: &str = "expression";
const QUALIFIED_PARTS: usize = 3;
const NESTED: [&str; 2] = ["lambdaExpression", "classBody"];

/// Which methods are scanned in place of the constructors.
pub struct Scanned {
    /// The names of the methods to scan; empty scans the constructors.
    pub methods: BTreeSet<String>,
    /// When not empty, a scanned method has exactly one parameter of one of these types.
    pub parameter_types: BTreeSet<String>,
}

/// The finder of the `constructor-calls-overridable-method` check; `{value}` is the method.
pub fn constructor_calls_overridable_method(scanned: Scanned) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == "classDeclaration")
            .iter()
            .filter(|visit| !modifiers(visit).iter().any(|m| m == "final"))
            .flat_map(|visit| reports_of(visit.node, &scanned))
            .collect()
    })
}

fn reports_of(class: &SyntaxNode, scanned: &Scanned) -> Vec<Hit> {
    let members = members_of(class);
    let overridable: BTreeSet<String> = members
        .iter()
        .filter(|m| m.node.kind == METHOD)
        .filter(|m| {
            let held = holder_modifiers(m.holder);
            !["private", "static", "final"]
                .iter()
                .any(|word| held.iter().any(|h| h == word))
        })
        .map(|m| name(m.node))
        .collect();
    let mut hits = Vec::new();
    for member in members.iter().filter(|m| is_scanned(m.node, scanned)) {
        collect(member.node, &overridable, &mut hits);
    }
    hits
}

fn is_scanned(declaration: &SyntaxNode, scanned: &Scanned) -> bool {
    if scanned.methods.is_empty() {
        return declaration.kind == CONSTRUCTOR;
    }
    declaration.kind == METHOD
        && scanned.methods.contains(&name(declaration))
        && has_parameters(declaration, scanned)
}

fn has_parameters(method: &SyntaxNode, scanned: &Scanned) -> bool {
    if scanned.parameter_types.is_empty() {
        return true;
    }
    match parameter_types(method).as_slice() {
        [only] => scanned.parameter_types.contains(only),
        _ => false,
    }
}

fn collect(node: &SyntaxNode, overridable: &BTreeSet<String>, hits: &mut Vec<Hit>) {
    for child in &node.children {
        if NESTED.contains(&child.kind.as_str()) {
            continue;
        }
        if child.kind == EXPRESSION {
            hits.extend(call_on(child, overridable));
        }
        collect(child, overridable, hits);
    }
}

fn call_on(expression: &SyntaxNode, overridable: &BTreeSet<String>) -> Option<Hit> {
    let parts = &expression.children;
    let bare = parts.len() == 1 && parts[0].kind == METHOD_CALL;
    let via_this =
        parts.len() == QUALIFIED_PARTS && text(&parts[0]) == "this" && parts[2].kind == METHOD_CALL;
    if !bare && !via_this {
        return None;
    }
    let called = name(parts.last()?);
    overridable
        .contains(&called)
        .then(|| Hit::with(expression.span, called))
}
