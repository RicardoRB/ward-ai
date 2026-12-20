//! Declarations of a Java file as entries: a node with its modifiers, and the types they declare.

use super::syntax::{child, children, name_of};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) use crate::domain::types::members::{Entry, body_entries, is_type, top_level};

/// The names of the class variables a declaration lists.
pub(super) fn variable_names(declaration: &SyntaxNode) -> Vec<String> {
    child(declaration, "typeParameters")
        .map(|list| {
            children(list, "typeParameter")
                .into_iter()
                .map(name_of)
                .collect()
        })
        .unwrap_or_default()
}
