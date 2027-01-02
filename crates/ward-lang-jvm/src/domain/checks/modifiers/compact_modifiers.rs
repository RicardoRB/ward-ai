//! Redundant modifiers on the fields and methods declared directly in a compact source file.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const METHOD_MODIFIERS: [&str; 6] = ["public", "protected", "private", "static", "final", "strictfp"];
const FIELD_MODIFIERS: [&str; 4] = ["public", "protected", "private", "static"];
/// What a variable-arity method with `@SafeVarargs` needs: the annotation is valid only on these.
const KEPT_BY_SAFE_VARARGS: [&str; 3] = ["final", "static", "private"];

/// The method of a member: the declaration itself, or the one a generic declaration wraps.
fn method_of(member: &SyntaxNode) -> Option<&SyntaxNode> {
    match member.kind.as_str() {
        "methodDeclaration" => Some(member),
        "genericMethodDeclaration" => member.child("methodDeclaration"),
        _ => None,
    }
}

fn is_variable_arity(method: &SyntaxNode) -> bool {
    method.child("formalParameters").is_some_and(|parameters| {
        all_descendants(parameters).into_iter().any(|n| n.kind == "formalParameter" && n.child("'...'").is_some())
    })
}

fn has_safe_varargs(holder: &SyntaxNode) -> bool {
    kids(holder, "modifier").into_iter().flat_map(all_descendants).any(|a| {
        a.kind == "annotation" && a.child("qualifiedName").is_some_and(|n| text(n).rsplit('.').next() == Some("SafeVarargs"))
    })
}

/// The modifiers that a method needs because it overrides one of `Object`, whose access it must
/// not weaken: `public` on `toString`, `hashCode` and `equals(Object)`, and `public` or
/// `protected` on `clone` and `finalize`.
fn override_access(method: &SyntaxNode) -> &'static [&'static str] {
    let types: Vec<String> = method.child("formalParameters")
        .into_iter()
        .flat_map(all_descendants)
        .filter(|n| n.kind == "formalParameter")
        .filter_map(|p| p.child("typeType").map(text))
        .collect();
    let types: Vec<&str> = types.iter().map(String::as_str).collect();
    match (method.child("identifier").map(text).as_deref(), types.as_slice()) {
        (Some("toString" | "hashCode"), []) | (Some("equals"), ["Object" | "java.lang.Object"]) => &["public"],
        (Some("clone" | "finalize"), []) => &["public", "protected"],
        _ => &[],
    }
}

/// The modifiers of one direct member of a compact source file that the language does not need.
fn redundant_modifiers(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(member) = holder.child("memberDeclaration").and_then(|m| m.children.first()) else {
        return Vec::new();
    };
    let (allowed, kept): (&[&str], &[&str]) = match method_of(member) {
        Some(method) if has_safe_varargs(holder) && is_variable_arity(method) => (&METHOD_MODIFIERS, &KEPT_BY_SAFE_VARARGS),
        Some(_) => (&METHOD_MODIFIERS, &[]),
        None if member.kind == "fieldDeclaration" => (&FIELD_MODIFIERS, &[]),
        None => return Vec::new(),
    };
    let access = method_of(member).map_or(&[][..], override_access);
    kids(holder, "modifier")
        .into_iter()
        .filter(|m| {
            let word = text(m);
            allowed.contains(&word.as_str()) && !kept.contains(&word.as_str()) && !access.contains(&word.as_str())
        })
        .collect()
}

/// Every `public`, `protected`, `private`, `static`, `final` or `strictfp` on a method, and every
/// `public`, `protected`, `private` or `static` on a field, declared directly in a compact source file.
pub fn redundant_modifier_compact_source() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "compactCompilationUnit")
            .into_iter()
            .flat_map(|unit| kids(unit.node, "classBodyDeclaration"))
            .flat_map(redundant_modifiers)
            .map(|modifier| Hit::at(modifier.span))
            .collect()
    })
}
