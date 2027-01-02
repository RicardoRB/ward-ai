//! `memory-manager-finalizer`: a class derived from `MemoryManager<T>` that declares a finalizer.
//! A span handed out by the manager can still be in use when the finalizer frees the memory.

use super::tree::{has_ancestor, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("memory-manager-finalizer", (KINDS, &[FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration"];
const MANAGER: &str = "System.Buffers.MemoryManager";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .into_iter()
        .filter(|d| d.node.kind == "class_declaration" && types.members_of(&d.node.span).is_some_and(|m| has_ancestor(m, MANAGER)))
        .flat_map(|d| d.members.into_iter().filter(|m| m.body.kind == "finalizer_declaration").map(|m| m.body.span))
        .collect()
}
