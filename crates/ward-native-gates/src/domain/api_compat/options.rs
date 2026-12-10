//! The keys of a `[checks.api-compat]` table.

/// `base`, `include` and `modules` of an `api-compat` check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiCompatOptions {
    /// The ref to compare with; the latest release tag before `HEAD` when unset.
    pub base: Option<String>,
    /// Name prefixes of the packages or types that are the API; all when empty.
    pub include: Vec<String>,
    /// Module directories whose types are the API; all when empty.
    pub modules: Vec<String>,
}
