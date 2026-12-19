//! Absolute imports of a name that starts with an underscore.
use super::helpers::of_kinds;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

fn is_private(name: &str) -> bool {
    name.starts_with('_') && name != "_" && !(name.starts_with("__") && name.ends_with("__"))
}

/// The words of an import that name a module or an imported name, aliases left out.
fn imported_words(import: &SyntaxNode) -> Vec<String> {
    let tokens: Vec<String> = leaves(import).into_iter().map(text).collect();
    let mut words = Vec::new();
    let mut after_as = false;
    for token in tokens.iter().skip(1) {
        match token.as_str() {
            "as" => after_as = true,
            "," | "(" | ")" => after_as = false,
            "import" | "." | "..." => {}
            word if !after_as => words.push(word.to_owned()),
            _ => {}
        }
    }
    words
}

/// An absolute import of a module or name that starts with an underscore.
#[must_use]
pub fn import_private_name(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["import_name", "import_from"])
        .into_iter()
        .filter(|visit| {
            let relative = visit.node.kind == "import_from" && leaves(visit.node).get(1).is_some_and(|t| text(t).starts_with('.'));
            // `_typeshed` is the stub-only module that typeshed documents for typing-only imports.
            let words = imported_words(visit.node);
            let typeshed = words.first().is_some_and(|word| word == "_typeshed");
            !relative && !typeshed && words.iter().any(|word| is_private(word))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
