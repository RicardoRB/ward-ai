//! Hand-written wakers that do nothing.
use super::Found;
use crate::domain::trees::{all, child, children, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// An `impl Wake for Type` whose methods all have empty bodies, where `Wake` is the trait of `std::task`: the file
/// imports it from a `task` module, or the impl names its path. A type of the file that holds data or has a `Drop`
/// impl is left out: the waker owns something whose drop a test may watch, which `Waker::noop()` would not do.
pub(super) fn manual_noop_waker(root: &SyntaxNode) -> Vec<Found> {
    let imported = all(root, "useDeclaration").into_iter().any(|u| spells(u, "task") && spells(u, "Wake"));
    all(root, "traitImpl")
        .into_iter()
        .filter_map(|block| {
            let path = child(block, "typePath")?;
            let written = text(path);
            let is_wake = written.ends_with("task::Wake") || imported && written == "Wake";
            let methods: Vec<&SyntaxNode> =
                children(block, "associatedItem").filter_map(|m| child(m, "function_")).collect();
            let empty = methods.iter().all(|m| child(m, "blockExpression").is_some_and(is_empty));
            let stateless = !owns_state(root, &self_type(block));
            (is_wake && !methods.is_empty() && empty && stateless).then(|| Found::sure(path.span))
        })
        .collect()
}

/// Whether an identifier of `node` is spelled `word`.
fn spells(node: &SyntaxNode, word: &str) -> bool {
    node.kind == "identifier" && text(node) == word || node.children.iter().any(|c| spells(c, word))
}

/// A block of braces and comments only.
fn is_empty(block: &SyntaxNode) -> bool {
    block.children.iter().all(|c| matches!(c.kind.as_str(), "'{'" | "'}'" | "comment"))
}

/// The type an impl is written for: the text after `for`, up to the body or a `where` clause.
fn self_type(block: &SyntaxNode) -> String {
    let written = text(block);
    let after = written.split_once("for").map_or("", |(_, rest)| rest);
    after.split(['{', ';']).next().unwrap_or_default().split("where").next().unwrap_or_default().to_owned()
}

/// Whether a struct of the file named `name` has fields, or the file has `impl Drop for name`.
fn owns_state(root: &SyntaxNode, name: &str) -> bool {
    let drops = all(root, "traitImpl").into_iter().any(|b| text(b).starts_with("implDropfor") && self_type(b) == name);
    let fields = all(root, "struct_").into_iter().any(|d| {
        let written = text(d);
        let head = written.strip_prefix("struct").unwrap_or(&written);
        head.starts_with(name) && head[name.len()..].starts_with(['{', '(', '<']) && !head.starts_with(&format!("{name}{{}}"))
    });
    drops || fields
}
