//! Private nested types that nothing names.
use crate::domain::checks::node_readers::identifier_span;
use crate::domain::checks::jnodes::{
    modifiers, name,
};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{leaves, text, visits};

const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
];

// ---- nested classes ----

/// A private nested type whose name appears nowhere outside its own declaration.
pub fn unused_nested_class() -> FindBoxed {
    Box::new(|root, _| {
        let names: Vec<(usize, String)> = leaves(root)
            .into_iter()
            .filter(|leaf| leaf.kind == "IDENTIFIER")
            .map(|leaf| (leaf.span.start_offset(), text(leaf)))
            .collect();
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPE_KINDS.contains(&k)) {
            let nested = visit
                .ancestors
                .iter()
                .any(|a| TYPE_KINDS.contains(&a.kind.as_str()));
            let written = modifiers(&visit);
            let plain_private = written.iter().any(|m| m == "private")
                && !written.iter().any(|m| m.starts_with('@'));
            let own = name(visit.node);
            let (start, end) = (visit.node.span.start_offset(), visit.node.span.end_offset());
            let used = names
                .iter()
                .any(|(at, word)| *word == own && (*at < start || *at >= end));
            if nested && plain_private && !own.is_empty() && !used {
                hits.push(Hit::with(identifier_span(visit.node), own));
            }
        }
        hits
    })
}
