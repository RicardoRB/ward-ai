//! Booleans named for what they are not.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    holder_modifiers, kid,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- names ----

/// Whether `method` says it overrides, so its name is chosen elsewhere.
fn is_override(method: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    method.kind == members::METHOD
        && ancestors.iter().rev().take(2).any(|holder| holder_modifiers(holder).iter().any(|m| m == "@Override"))
}

/// A boolean named for what it is not, such as `isNotReady`: a negation of it reads twice.
pub fn negative_boolean() -> FindBoxed {
    let negative = regex("^(?:is)?[nN]ot[A-Z]\\w*$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            matches!(k, "fieldDeclaration" | "localVariableDeclaration" | "formalParameter" | "methodDeclaration")
        }) {
            let node = visit.node;
            let written = kid(node, "typeType").or_else(|| kid(node, "typeTypeOrVoid")).map(text);
            if !matches!(written.as_deref(), Some("boolean" | "Boolean")) || is_override(node, &visit.ancestors) {
                continue;
            }
            let mut named: Vec<&SyntaxNode> = Vec::new();
            if node.kind == members::METHOD {
                named.extend(kid(node, "identifier"));
            } else if node.kind == "formalParameter" {
                named.extend(kid(node, "variableDeclaratorId"));
            } else {
                named.extend(all_descendants(node).into_iter().filter(|n| n.kind == "variableDeclaratorId"));
            }
            hits.extend(
                named
                    .into_iter()
                    .filter(|n| negative.is_match(&text(n)))
                    .map(|n| Hit::with(n.span, text(n))),
            );
        }
        hits
    })
}
