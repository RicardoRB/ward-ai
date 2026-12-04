//! The error of an analysis that could not finish.

use std::error::Error;
use std::fmt;

/// An analysis failed; the message says why and the source says what caused it.
#[derive(Debug)]
pub struct AnalysisFailed {
    message: String,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl AnalysisFailed {
    /// A failure with no cause.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    /// A failure with the error that caused it.
    #[must_use]
    pub fn caused_by(
        message: impl Into<String>,
        cause: impl Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            message: message.into(),
            source: Some(Box::new(cause)),
        }
    }
}

impl fmt::Display for AnalysisFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for AnalysisFailed {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|cause| cause as &(dyn Error + 'static))
    }
}
