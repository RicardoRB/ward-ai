//! Locks on fields that change or belong to another owner.
use crate::domain::checks::node_readers::{declared_names, fields_where};
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    kid, modifiers,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The children of `synchronized (lock) { ... }` at least: the keyword, the lock and the block.
const SYNCHRONIZED_PARTS: usize = 4;

/// Nodes that open a new class body, where `super` and the fields mean something else.
const BODIES: [&str; 7] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
    "classCreatorRest",
    "enumConstant",
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- locks ----

fn locking_type<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|a| BODIES.contains(&a.kind.as_str()))
        .copied()
        .filter(|a| a.kind == "classDeclaration")
}

fn enclosing_code<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR)
        .copied()
}

/// A `synchronized` block on a field of its class that is not `final`: the lock object can change
/// under the threads that hold it.
pub fn synchronize_on_non_final_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            let parts = &visit.node.children;
            if parts.len() < SYNCHRONIZED_PARTS || parts[0].kind != "'synchronized'" {
                continue;
            }
            let Some(class) = locking_type(&visit.ancestors) else {
                continue;
            };
            let lock = text(&parts[2]);
            let (field, explicit) = match lock.strip_prefix("this.") {
                Some(rest) => (rest.to_owned(), true),
                None => (lock.clone(), false),
            };
            let fields = fields_where(class, |written| !written.iter().any(|m| m == "final"));
            let locals = enclosing_code(&visit.ancestors).map(declared_names).unwrap_or_default();
            if fields.contains(&field) && (explicit || !locals.contains(&field)) {
                hits.push(Hit::with(parts[2].span, field));
            }
        }
        hits
    })
}

/// A static member guarded by `this`: the lock belongs to an instance, the member to the class.
pub fn static_guarded_by_instance() -> FindBoxed {
    let guarded = regex("^@(?:[\\w.]*\\.)?GuardedBy\\((?:value=)?\"this\"\\)$");
    Box::new(move |root, _| {
        visits(root, &|k| k == members::FIELD || k == members::METHOD)
            .into_iter()
            .filter(|v| {
                let written = modifiers(v);
                written.iter().any(|m| m == "static") && written.iter().any(|m| guarded.is_match(m))
            })
            .map(|v| {
                let at = kid(v.node, "identifier")
                    .or_else(|| all_descendants(v.node).into_iter().find(|n| n.kind == "variableDeclaratorId"))
                    .unwrap_or(v.node);
                Hit::at(at.span)
            })
            .collect()
    })
}
