//! What a type extends and implements, and the annotations a declaration writes.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::serialization::serializable_fields::simple;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const MODIFIER_KINDS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];

// ---- serial-constructor ----

pub fn implemented(class: &SyntaxNode) -> Vec<String> {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'implements'")
        .map(|pair| {
            kids(&pair[1], "typeType")
                .into_iter()
                .map(|t| simple(&text(t)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn superclass(class: &SyntaxNode) -> Option<String> {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'extends'")
        .map(|pair| simple(&text(&pair[1])))
}

pub fn annotation_name(annotation: &SyntaxNode) -> String {
    let written = text(annotation);
    let bare = written.split('(').next().unwrap_or(&written);
    bare.rsplit(['.', '@']).next().unwrap_or(bare).to_owned()
}

pub fn annotations(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    holder
        .children
        .iter()
        .filter(|c| MODIFIER_KINDS.contains(&c.kind.as_str()))
        .flat_map(all_descendants)
        .filter(|n| n.kind == "annotation")
        .collect()
}
