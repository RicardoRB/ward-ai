/// ```
/// assert_eq!(1, 1);
/// ```
pub fn run() {}

// #[test]
pub const TEXT: &str = "/// #[test]";

/// ```ignore
/// #[test]
/// fn skipped() {}
/// ```
pub fn ignored() {}

/// ```no_run
/// #[test]
/// fn built_only() {}
/// ```
pub fn not_run() {}

/// ```rust,compile_fail
/// #[test]
/// fn rejected() {}
/// ```
pub fn rejected() {}

/// ```text
/// #[test]
/// ```
pub fn quoted() {}

/// Mark each with
/// #[test] in your own crate.
pub fn prose() {}

/// ```test_harness
/// #[test]
/// fn runs() {}
/// ```
pub fn harness() {}
