//! Absolute imports of a name that starts with an underscore. An import whose names the file only
//! writes in type annotations runs nothing that uses them.
use super::helpers::of_kinds;
use super::support::Hit;
use std::collections::BTreeSet;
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

/// The names an import binds: each alias, else the imported name or the first module of a path.
pub(super) fn bound_names(import: &SyntaxNode) -> Vec<String> {
    let tokens: Vec<String> = leaves(import).into_iter().map(text).collect();
    let mut after = tokens.split(|token| token == "import");
    let listed: Vec<&String> = after.nth(1).map_or_else(Vec::new, |rest| rest.iter().collect());
    listed
        .split(|token| *token == ",")
        .filter_map(|one| {
            let words: Vec<&&String> = one.iter().filter(|token| !matches!(token.as_str(), "(" | ")")).collect();
            match words.iter().position(|word| word.as_str() == "as") {
                Some(at) => words.get(at + 1).map(|word| (**word).clone()),
                None => words.first().map(|word| (**word).clone()),
            }
        })
        .collect()
}

/// The annotations of parameters, returns and annotated assignments.
pub(super) fn annotations(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["tfpdef", "annassign", "funcdef"]) {
        let separator = if visit.node.kind == "funcdef" { "->" } else { ":" };
        let pairs = visit.node.children.windows(2);
        found.extend(pairs.filter(|pair| text(&pair[0]) == separator).map(|pair| &pair[1]));
    }
    found
}

/// The names that the file writes outside its imports, apart from annotations, and the names that
/// its annotations write, quoted ones included.
struct Uses {
    run: BTreeSet<String>,
    annotated: BTreeSet<String>,
}

fn uses(root: &SyntaxNode) -> Uses {
    let written = annotations(root);
    let inside: BTreeSet<usize> = written.iter().flat_map(|a| leaves(a)).map(|leaf| leaf.span.start_offset()).collect();
    let imported: BTreeSet<usize> = of_kinds(root, &["import_name", "import_from"])
        .iter()
        .flat_map(|visit| leaves(visit.node))
        .map(|leaf| leaf.span.start_offset())
        .collect();
    let run = leaves(root)
        .into_iter()
        .filter(|leaf| !inside.contains(&leaf.span.start_offset()) && !imported.contains(&leaf.span.start_offset()))
        .map(text)
        .collect();
    let annotated = written
        .iter()
        .flat_map(|a| leaves(a))
        .flat_map(|leaf| {
            let token = text(leaf);
            token.split(|c: char| !c.is_alphanumeric() && c != '_').map(str::to_owned).collect::<Vec<_>>()
        })
        .collect();
    Uses { run, annotated }
}

impl Uses {
    fn only_annotates(&self, names: &[String]) -> bool {
        !names.is_empty() && names.iter().all(|name| self.annotated.contains(name) && !self.run.contains(name))
    }
}

/// An absolute import of a module or name that starts with an underscore.
#[must_use]
pub fn import_private_name(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let uses = uses(root);
    of_kinds(root, &["import_name", "import_from"])
        .into_iter()
        .filter(|visit| {
            let relative = visit.node.kind == "import_from" && leaves(visit.node).get(1).is_some_and(|t| text(t).starts_with('.'));
            // `_typeshed` is the stub-only module that typeshed documents for typing-only imports.
            let words = imported_words(visit.node);
            let typeshed = words.first().is_some_and(|word| word == "_typeshed");
            !relative && !typeshed && words.iter().any(|word| is_private(word)) && !uses.only_annotates(&bound_names(visit.node))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
