/// A claim with a source[^1].
///
/// [^1]: the source
pub fn claim() {}

/// Letters are a character class, not a footnote: [^abc].
pub fn class() {}

/// An escaped reference \[^1] is plain text, and so is `[^1]` in code.
pub fn escaped() {}

/// A definition line like
/// [^2]: text
/// is not a reference.
pub fn definition() {}
