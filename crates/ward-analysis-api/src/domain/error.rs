//! The error of a value that breaks the rule of its type.

use std::error::Error;
use std::fmt;

/// A constructor refused its input; the text says which rule it breaks. The Java records throw
/// `IllegalArgumentException` for the same cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidArgument(String);

impl InvalidArgument {
    /// An error that names the broken rule.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for InvalidArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for InvalidArgument {}
