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

/// Whether `name` is written in the tree anywhere but as the first part of a dotted access, a
/// call or a subscript (`name.attribute`, `name(...)`, `name[...]`) or as an attribute: it may be
/// bound there, as an import, a parameter, a target or a definition.
pub(super) fn may_be_bound(node: &SyntaxNode, name: &str) -> bool {
    match node.kind.as_str() {
        "atom_expr" => atom_expr_may_bind(node, name),
        "trailer" if node.children.first().is_some_and(|first| text(first) == ".") => false,
        _ if node.children.is_empty() => node.kind == "NAME" && text(node) == name,
        _ => node.children.iter().any(|child| may_be_bound(child, name)),
    }
}

fn atom_expr_may_bind(node: &SyntaxNode, name: &str) -> bool {
    let accessed = node.children.iter().any(|child| child.kind == "trailer");
    node.children.iter().any(|child| {
        let used = accessed && child.kind == "atom" && leaves(child).len() == 1 && text(leaves(child)[0]) == name;
        !used && may_be_bound(child, name)
    })
}

/// Whether the lambda has the parameter `name`.
pub(super) fn lambda_has_parameter(lambda: &SyntaxNode, name: &str) -> bool {
    lambda
        .children
        .iter()
        .filter(|child| child.kind == "varargslist")
        .flat_map(|list| list.children.iter().filter(|parameter| parameter.kind == "vfpdef"))
        .any(|parameter| leaves(parameter).first().is_some_and(|first| text(first) == name))
}
