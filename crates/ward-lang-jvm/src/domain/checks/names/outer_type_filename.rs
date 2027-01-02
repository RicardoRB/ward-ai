//! The type that should carry the name of the file.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text};

fn type_identifier(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    if declaration.kind != "typeDeclaration" {
        return None;
    }
    let skip: BTreeSet<String> = ["classOrInterfaceModifier", "annotation"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    first_descendant(declaration, "identifier", &skip)
}

/// The last top-level type that should carry the file's name but does not.
pub fn outer_type_filename() -> FindBoxed {
    Box::new(|root, unit| {
        let path = unit.path();
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let Some(expected) = file.strip_suffix(".java") else {
            return Vec::new();
        };
        let types: Vec<&SyntaxNode> = root
            .children
            .iter()
            .filter(|t| type_identifier(t).is_some())
            .collect();
        let mut candidates = Vec::new();
        for (index, declaration) in types.iter().enumerate() {
            let public = declaration
                .children
                .iter()
                .any(|c| c.kind == "classOrInterfaceModifier" && text(c) == "public");
            if index == 0 || public {
                if type_identifier(declaration).is_some_and(|id| text(id) == expected) {
                    return Vec::new();
                }
                candidates.push(*declaration);
            }
        }
        candidates
            .last()
            .and_then(|wrong| type_identifier(wrong))
            .map(|id| Hit::with_limit(id.span, text(id), expected))
            .into_iter()
            .collect()
    })
}
