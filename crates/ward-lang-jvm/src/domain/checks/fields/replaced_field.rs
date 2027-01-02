//! Whether a call may give a field another value between a test of it and its use.
use crate::domain::checks::bindings::{Binding, resolve};
use crate::domain::checks::dominance::written_targets;
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kid, kids, methods_of, name};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// Whether `subject`, the value that `cast` casts, is a field that a call after the offset `tested`
/// and before the cast may assign: a method of the class that assigns it, itself or through
/// another, or, for a field that is not private, a method the class does not declare.
pub(crate) fn replaced_by_call(ancestors: &[&SyntaxNode], cast: &SyntaxNode, subject: &str, tested: usize) -> bool {
    let field = subject.strip_prefix("this.");
    let visit = Visit { node: cast, ancestors: ancestors.to_vec() };
    if field.is_none() && !matches!(resolve(&visit, subject), Some(Binding::Field) | None) {
        return false;
    }
    let field = field.unwrap_or(subject);
    let Some(class) = ancestors.iter().rev().find(|a| a.kind == "classBody") else {
        return true;
    };
    let modifiers = declared_modifiers(class, field);
    if modifiers.iter().any(|word| word == "final") {
        return false;
    }
    let private = modifiers.iter().any(|word| word == "private");
    let methods = methods_of(class);
    let writers = writers(&methods, field);
    let declared: BTreeSet<String> = methods.iter().map(|method| name(method)).collect();
    let Some(member) = ancestors.iter().rev().find(|a| a.kind == "classBodyDeclaration") else {
        return true;
    };
    all_descendants(member)
        .into_iter()
        .filter(|node| node.span.start_offset() >= tested && node.span.start_offset() < cast.span.start_offset())
        .any(|node| match own_call(node) {
            Some(called) => writers.contains(&called) || !private && !declared.contains(&called),
            // Code that is handed the object may assign what it can see.
            None => !private && node.kind == "arguments" && all_descendants(node).iter().any(|n| text(n) == "this"),
        })
}

/// The name of the method that `node` calls on this object.
fn own_call(node: &SyntaxNode) -> Option<String> {
    let call = match node.children.as_slice() {
        [call] if call.kind == "methodCall" => call,
        [receiver, _, call] if call.kind == "methodCall" && matches!(text(receiver).as_str(), "this" | "super") => call,
        _ => return None,
    };
    kid(call, "identifier").map(text)
}

/// The methods that assign the field, directly or through a call of another of them.
fn writers(methods: &[&SyntaxNode], field: &str) -> BTreeSet<String> {
    let own = format!("this.{field}");
    let mut found: BTreeSet<String> = methods
        .iter()
        .filter(|method| {
            written_targets(method).iter().any(|(target, _)| {
                let target = text(target);
                target == field || target == own
            })
        })
        .map(|method| name(method))
        .collect();
    loop {
        let more: Vec<String> = methods
            .iter()
            .filter(|method| !found.contains(&name(method)))
            .filter(|method| all_descendants(method).into_iter().filter_map(own_call).any(|called| found.contains(&called)))
            .map(|method| name(method))
            .collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// The modifiers of the field of the class body; none when it does not declare it.
fn declared_modifiers(class: &SyntaxNode, field: &str) -> Vec<String> {
    kids(class, "classBodyDeclaration")
        .into_iter()
        .filter(|member| {
            kid(member, "memberDeclaration")
                .and_then(|m| kid(m, "fieldDeclaration"))
                .is_some_and(|declaration| field_names(declaration).iter().any(|n| n == field))
        })
        .flat_map(holder_modifiers)
        .collect()
}
