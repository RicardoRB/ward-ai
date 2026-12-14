//! Redundant modifiers on the fields and methods declared directly in a compact source file.
use super::jnodes::{kid, kids};
use super::support::{FindBoxed, Hit, all_descendants};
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
        "genericMethodDeclaration" => kid(member, "methodDeclaration"),
        _ => None,
    }
}

fn is_variable_arity(method: &SyntaxNode) -> bool {
    kid(method, "formalParameters").is_some_and(|parameters| {
        all_descendants(parameters).into_iter().any(|n| n.kind == "formalParameter" && kid(n, "'...'").is_some())
    })
}

fn has_safe_varargs(holder: &SyntaxNode) -> bool {
    kids(holder, "modifier").into_iter().flat_map(all_descendants).any(|a| {
        a.kind == "annotation" && kid(a, "qualifiedName").is_some_and(|n| text(n).rsplit('.').next() == Some("SafeVarargs"))
    })
}

/// The modifiers of one direct member of a compact source file that the language does not need.
fn redundant_modifiers(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(member) = kid(holder, "memberDeclaration").and_then(|m| m.children.first()) else {
        return Vec::new();
    };
    let (allowed, kept): (&[&str], &[&str]) = match method_of(member) {
        Some(method) if has_safe_varargs(holder) && is_variable_arity(method) => (&METHOD_MODIFIERS, &KEPT_BY_SAFE_VARARGS),
        Some(_) => (&METHOD_MODIFIERS, &[]),
        None if member.kind == "fieldDeclaration" => (&FIELD_MODIFIERS, &[]),
        None => return Vec::new(),
    };
    kids(holder, "modifier")
        .into_iter()
        .filter(|m| {
            let word = text(m);
            allowed.contains(&word.as_str()) && !kept.contains(&word.as_str())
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
