//! Hand-written wakers that do nothing.
use super::Found;
use crate::domain::trees::{all, child, children, count_tokens, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// An `impl Wake for Type` whose methods all have empty bodies, where `Wake` is the trait of `std::task`: the file
/// imports it from a `task` module, or the impl names its path. A type of the file that holds data or has a `Drop`
/// impl is left out: the waker owns something whose drop a test may watch, which `Waker::noop()` would not do. So is
/// a type whose `Arc` the file keeps: a test that binds `Arc::new(Type)` to a name, or names the type anywhere else,
/// counts, clones or compares that `Arc`, which `Waker::noop()` cannot give.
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
            // the walks over the whole file come last, for a waker that does nothing
            let stateless = || {
                let own = self_type(block);
                !owns_state(root, &own) && !kept_apart(root, &own)
            };
            (is_wake && !methods.is_empty() && empty && stateless()).then(|| Found::sure(path.span))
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
        names_struct(&written, name) && !head[name.len()..].starts_with(';') && !head.starts_with(&format!("{name}{{}}"))
    });
    drops || fields
}

/// Whether the written struct is the one called `name`.
fn names_struct(written: &str, name: &str) -> bool {
    let head = written.strip_prefix("struct").unwrap_or(written);
    head.starts_with(name) && head[name.len()..].starts_with(['{', '(', '<', ';'])
}

/// Whether the file names `name` anywhere but its struct, its impls and an `Arc::new(name)` that is not bound to a
/// variable at once.
fn kept_apart(root: &SyntaxNode, name: &str) -> bool {
    let mut uses = Uses { name, call: format!("Arc::new({name})"), accounted: 0, bound: false };
    uses.walk(root);
    uses.bound || count_tokens(root, "NON_KEYWORD_IDENTIFIER", name) > uses.accounted
}

/// The mentions of a type that only declare it, implement a trait for it or make a waker of it.
struct Uses<'a> {
    name: &'a str,
    call: String,
    accounted: usize,
    bound: bool,
}

impl Uses<'_> {
    fn walk(&mut self, node: &SyntaxNode) {
        let declares = match node.kind.as_str() {
            "struct_" => names_struct(&text(node), self.name),
            "traitImpl" => self_type(node) == self.name,
            "expression" => text(node) == self.call,
            _ => false,
        };
        if declares {
            self.accounted += count_tokens(node, "NON_KEYWORD_IDENTIFIER", self.name);
            return;
        }
        if node.kind == "letStatement" {
            self.bound |= children(node, "expression").last().is_some_and(|value| text(value) == self.call);
        }
        node.children.iter().for_each(|c| self.walk(c));
    }
}
