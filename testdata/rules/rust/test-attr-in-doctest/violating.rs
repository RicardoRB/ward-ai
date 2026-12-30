/// ```
/// #[test]
/// fn checks() {}
/// ```
pub fn run() {}

/// ```ignore
/// skipped();
/// ```
///
/// ```rust,should_panic
/// #[test]
/// fn fails() {}
/// ```
pub fn after_an_ignored_block() {}

/// An indented block is code:
///
///     #[test]
///     fn checks() {}
pub fn indented() {}
