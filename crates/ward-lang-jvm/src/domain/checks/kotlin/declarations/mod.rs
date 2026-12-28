//! The Kotlin checks of detekt's empty-blocks, complexity and naming sets, as the Java
//! `KotlinDeclarationChecks` family builds them.
pub mod blocks;
mod factory;
pub mod files;
pub mod names;
pub mod structure;

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves};

const VALUE: &str = "{value}";
const MAX: &str = "{max}";

/// The message with `{value}` and `{max}` replaced.
pub(crate) fn fill(template: &str, value: &str, max: &str) -> String {
    template.replace(VALUE, value).replace(MAX, max)
}

/// The first child of `node` of `kind`.
pub(crate) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// The words of the children of `node` whose kind `list` accepts, in source order.
pub(crate) fn words_of(node: &SyntaxNode, list: impl Fn(&str) -> bool) -> Vec<String> {
    node.children
        .iter()
        .filter(|c| list(&c.kind))
        .flat_map(|c| leaves(c))
        .map(|leaf| leaf_text(leaf).to_owned())
        .collect()
}
