//! Where the code of a unit writes each name, as a token or as a `$name` of a string template; a
//! comment and the text of a string write none.

use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{code_name, leaves};

/// The offsets of each name in the code of a unit.
pub struct Mentions<'a>(HashMap<&'a str, Vec<usize>>);

impl<'a> Mentions<'a> {
    /// The names of the tree under `root`.
    #[must_use]
    pub fn of(root: &'a SyntaxNode) -> Self {
        let mut found: HashMap<&str, Vec<usize>> = HashMap::new();
        for leaf in leaves(root) {
            if let Some(name) = code_name(leaf) {
                found.entry(name).or_default().push(leaf.span.start_offset());
            }
        }
        Self(found)
    }

    /// Whether the code writes `name` outside its declaration.
    #[must_use]
    pub fn elsewhere(&self, name: &str, declaration: Span) -> bool {
        self.0.get(name).is_some_and(|places| {
            places.iter().any(|&at| at < declaration.start_offset() || at >= declaration.end_offset())
        })
    }
}
