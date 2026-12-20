//! The checks of how a value is used (#1279): each reports the places the compiler's facts mark
//! with its note, and nothing where the facts are missing.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// A check that reports every node of `kinds` that the facts give `note`.
struct NoteCheck {
    message: String,
    need: FactNeed,
    note: &'static str,
}

impl RuleCheck for NoteCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(&self, root: &SyntaxNode, _unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        collect(root, &self.need.node_kinds, types, self.note, &mut found);
        found.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn collect(node: &SyntaxNode, kinds: &BTreeSet<String>, types: &UnitTypeFacts, note: &str, found: &mut Vec<Span>) {
    if kinds.contains(node.kind.as_str()) && types.at(&node.span).annotations.iter().any(|known| known == note) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| collect(child, kinds, types, note, found));
}

/// The spans of the nodes of `kinds` that the facts give `note`.
pub(super) fn spans_noted(root: &SyntaxNode, kinds: &[&str], types: &UnitTypeFacts, note: &str) -> Vec<Span> {
    let kinds: BTreeSet<String> = kinds.iter().map(|kind| (*kind).to_owned()).collect();
    let mut found = Vec::new();
    collect(root, &kinds, types, note, &mut found);
    found
}

pub(super) fn noted(message: String, kinds: &[&str], note: &'static str) -> Box<dyn RuleCheck> {
    Box::new(NoteCheck { message, need: FactNeed::of(kinds, &[FactKind::Type]), note })
}

/// The last `.clone()` of a local value that nothing reads afterwards.
#[must_use]
pub fn redundant_clone(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["expression"], "usage:redundant-clone")
}

/// A collection that is written and never read.
#[must_use]
pub fn collection_is_never_read(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["identifier"], "usage:collection-never-read")
}

/// A binding of a number type that every use casts to another type.
#[must_use]
pub fn needless_type_cast(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["identifier"], "usage:needless-type-cast")
}

/// A write lock taken for a guard that is only read.
#[must_use]
pub fn readonly_write_lock(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["expression"], "usage:readonly-write-lock")
}

/// A `cloned()` of an iterator that the call after it does not need.
#[must_use]
pub fn redundant_iter_cloned(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["expression"], "usage:redundant-iter-cloned")
}

/// A trait imported by name that only its methods use.
#[must_use]
pub fn unused_trait_names(message: String) -> Box<dyn RuleCheck> {
    noted(message, &["useTree"], "usage:unused-trait-name")
}
