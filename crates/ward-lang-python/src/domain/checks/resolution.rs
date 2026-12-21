//! What the checks that resolve a library name share: the parameters around a place and the
//! imports of a package.
use super::helpers::of_kinds;
use super::bodies::own_scope;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, leaves, text};

/// Whether the file imports the package `package` or one of its modules.
pub(super) fn imports_package(root: &SyntaxNode, package: &str) -> bool {
    of_kinds(root, &["import_name", "import_from"]).into_iter().any(|visit| {
        let words: Vec<String> = leaves(visit.node).into_iter().map(text).collect();
        if visit.node.kind == "import_from" {
            return words.get(1).is_some_and(|name| name == package);
        }
        words.iter().enumerate().any(|(at, word)| {
            word == package && (at == 0 || words[at - 1] != ".")
        })
    })
}

/// The function parameters of a visit, the nearest function first.
fn functions<'t>(visit: &Visit<'t>) -> impl Iterator<Item = &'t SyntaxNode> {
    visit.ancestors.clone().into_iter().rev().filter(|a| a.kind == "funcdef")
}

/// How a function declares a parameter.
pub(super) enum Declared {
    /// With an annotation, as written.
    Annotated(String),
    /// Without one.
    Plain,
}

/// How the nearest function around the visit declares the parameter `name`, `None` when it
/// declares none.
pub(super) fn parameter_in(visit: &Visit<'_>, name: &str) -> Option<Declared> {
    functions(visit).find_map(|function| {
        own_scope(function, &["tfpdef"]).into_iter().find_map(|parameter| {
            let [first, rest @ ..] = parameter.children.as_slice() else { return None };
            if text(first) != name {
                return None;
            }
            Some(match rest {
                [colon, annotation, ..] if text(colon) == ":" => Declared::Annotated(text(annotation)),
                _ => Declared::Plain,
            })
        })
    })
}

/// Whether a function around the visit has the parameter `name`.
pub(super) fn has_parameter(visit: &Visit<'_>, name: &str) -> bool {
    parameter_in(visit, name).is_some()
}

/// The name a function around the visit is called, nearest first.
pub(super) fn enclosing_function_name(visit: &Visit<'_>) -> Option<String> {
    functions(visit).next().and_then(super::helpers::defined_name)
}

/// The identifiers of an annotation, `queue.Queue[int]` as `queue.Queue`: the dotted name before
/// the first bracket.
pub(super) fn annotation_name(annotation: &str) -> String {
    annotation.split('[').next().unwrap_or_default().split_whitespace().collect()
}
