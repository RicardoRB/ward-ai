//! The checks that report what the compiler's own name resolution marks (#1248).
use super::resolved;
use ward_analysis_api::domain::types::Resolved;
use ward_analysis_engine::domain::check::RuleCheck;

/// An import that nothing in its module or the modules below uses, by the compiler's own names.
#[must_use]
pub fn unused_imports(message: String) -> Box<dyn RuleCheck> {
    resolved(message, &["useTree"], Resolved::UnusedImport)
}

/// A private or crate-private item that nothing in the crate names.
#[must_use]
pub fn dead_code(message: String) -> Box<dyn RuleCheck> {
    resolved(message, &["identifier"], Resolved::UnusedItem)
}

/// A `.clone()` whose receiver is a `Copy` type.
#[must_use]
pub fn clone_on_copy(message: String) -> Box<dyn RuleCheck> {
    resolved(message, &["expression"], Resolved::CloneOnCopy)
}
