//! The names a file brings in with `use`, to spell a path that the analyzer cannot resolve (a crate
//! it has no sources for) the way the file means it: `Regex::new` after `use regex::Regex;` is
//! `regex::Regex`.
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasName};
use std::collections::BTreeMap;

/// The path each imported name stands for.
pub(super) struct Imports(BTreeMap<String, String>);

fn segments(path: &ast::Path) -> Vec<String> {
    path.segments().filter_map(|segment| segment.name_ref().map(|name| name.text().to_string())).collect()
}

impl Imports {
    /// The imports of every `use` under `root`.
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut names = BTreeMap::new();
        for leaf in root.descendants().filter_map(ast::UseTree::cast).filter(|tree| tree.use_tree_list().is_none() && tree.star_token().is_none()) {
            let chain: Vec<ast::UseTree> = leaf.syntax().ancestors().filter_map(ast::UseTree::cast).collect();
            let mut full: Vec<String> = chain.iter().rev().filter_map(ast::UseTree::path).flat_map(|path| segments(&path)).collect();
            if full.last().is_some_and(|last| last == "self") {
                full.pop();
            }
            let alias = leaf.rename().and_then(|rename| rename.name()).map(|name| name.text().to_string()).or_else(|| full.last().cloned());
            if let Some(alias) = alias.filter(|alias| alias != "_" && !full.is_empty()) {
                names.insert(alias, full.join("::"));
            }
        }
        Self(names)
    }

    /// `path` with its first name replaced by what it imports; none for a path that starts in the
    /// crate itself, which the analyzer resolves or no one can.
    pub(super) fn expand(&self, path: &ast::Path) -> Option<String> {
        let written = segments(path);
        let (first, rest) = written.split_first()?;
        if matches!(first.as_str(), "crate" | "self" | "super" | "Self") {
            return None;
        }
        let head = self.0.get(first).unwrap_or(first);
        Some(std::iter::once(head.as_str()).chain(rest.iter().map(String::as_str)).collect::<Vec<_>>().join("::"))
    }
}
