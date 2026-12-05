//! The project model of TypeScript and JavaScript files: modules, imports and exports.
//! Each fact is read from the syntax tree of one file; the project checks join them over the files.
pub mod aliases;
pub mod entries;
pub mod imports;
pub mod members;
pub mod modules;
pub mod paths;
pub(crate) mod tokens;

use std::collections::BTreeMap;
use tokens::{IDENTIFIER, Tokens, signed};
use ward_analysis_api::domain::ir::SyntaxNode;

/// How many times each identifier appears in `tree`, a declaration included.
#[must_use]
pub fn identifier_counts(tree: &SyntaxNode) -> BTreeMap<String, usize> {
    let tokens = Tokens::of(tree);
    let mut counts = BTreeMap::new();
    for i in 0..signed(tokens.len()) {
        if tokens.kind(i) == IDENTIFIER {
            *counts.entry(tokens.text(i).to_owned()).or_insert(0) += 1;
        }
    }
    counts
}
