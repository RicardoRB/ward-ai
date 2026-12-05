//! The imports of a Python file as references: `abs:a.b` for `import a.b`, and
//! `from:<level>:<module>:<name>` for a `from` import, with `*` for a star import.

use crate::domain::syntax::{children, dotted_name, text, tokens};
use ward_analysis_api::domain::ir::{Reference, SyntaxNode};

const DOT_LEVELS: usize = 1;
const ELLIPSIS_LEVELS: usize = 3;

/// The references of every import statement under `tree`, in source order.
#[must_use]
pub fn references(tree: &SyntaxNode) -> Vec<Reference> {
    let mut found = Vec::new();
    collect(tree, false, &mut found);
    found
}

fn collect(node: &SyntaxNode, type_checking: bool, found: &mut Vec<Reference>) {
    match node.kind.as_str() {
        "import_name" => import_name(node, type_checking, found),
        "import_from" => import_from(node, type_checking, found),
        _ => {
            let guarded = type_checking || is_type_checking_guard(node);
            node.children
                .iter()
                .for_each(|child| collect(child, guarded, found));
        }
    }
}

/// Whether `node` is an `if` whose condition is `TYPE_CHECKING` or a dotted one such as
/// `typing.TYPE_CHECKING`.
fn is_type_checking_guard(node: &SyntaxNode) -> bool {
    node.kind == "if_stmt"
        && node
            .children
            .iter()
            .find(|child| child.kind == "namedexpr_test")
            .map(spelled)
            .is_some_and(|word| word == "TYPE_CHECKING" || word.ends_with(".TYPE_CHECKING"))
}

/// The source text of a rule node, joined from its tokens.
fn spelled(node: &SyntaxNode) -> String {
    tokens(node).into_iter().map(text).collect()
}

fn reference(specifier: String, node: &SyntaxNode, type_checking: bool) -> Reference {
    Reference {
        specifier,
        span: node.span,
        type_checking,
    }
}

fn import_name(node: &SyntaxNode, type_checking: bool, found: &mut Vec<Reference>) {
    for names in children(node, "dotted_as_names") {
        for alias in children(names, "dotted_as_name") {
            for name in children(alias, "dotted_name") {
                let specifier = format!("abs:{}", dotted_name(name));
                found.push(reference(specifier, node, type_checking));
            }
        }
    }
}

fn import_from(node: &SyntaxNode, type_checking: bool, found: &mut Vec<Reference>) {
    let module = children(node, "dotted_name")
        .first()
        .map(|name| dotted_name(name))
        .unwrap_or_default();
    let prefix = format!("from:{}:{module}:", level(node));
    for name in imported_names(node) {
        found.push(reference(format!("{prefix}{name}"), node, type_checking));
    }
}

/// The relative level: one per dot, three per ellipsis token, zero for an absolute import.
fn level(node: &SyntaxNode) -> usize {
    node.children
        .iter()
        .map(|child| match text(child) {
            "." => DOT_LEVELS,
            "..." => ELLIPSIS_LEVELS,
            _ => 0,
        })
        .sum()
}

/// The imported names, or `*` for a star import.
fn imported_names(node: &SyntaxNode) -> Vec<String> {
    if node.children.iter().any(|child| text(child) == "*") {
        return vec!["*".to_owned()];
    }
    children(node, "import_as_names")
        .into_iter()
        .flat_map(|names| children(names, "import_as_name"))
        // The first name of an alias is the imported one; a name after `as` is the local alias.
        .filter_map(|alias| children(alias, "name").into_iter().next())
        .map(dotted_name)
        .collect()
}
