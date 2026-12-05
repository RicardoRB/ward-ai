//! The contract of a reader of the API of one language.

use super::types::ApiType;
use crate::domain::ir::{AnalysisLanguage, SourceUnit};
use crate::domain::port::LanguageFrontend;

/// A source file whose API cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiSurfaceError {
    /// The path of the file.
    pub path: String,
    /// What is wrong.
    pub message: String,
}

/// Tells whether a class of the libraries exists, by binary name (`java.util.Map$Entry`).
pub type LibraryExists<'a> = &'a dyn Fn(&str) -> bool;

/// Reads the API of the source files of one language.
pub trait ApiSurfaceReader: Send + Sync {
    /// The language this reader reads.
    fn language(&self) -> AnalysisLanguage;

    /// The types of `units`, sorted by name.
    ///
    /// # Errors
    /// Fails on the first file that does not parse.
    fn read(
        &self,
        units: &[SourceUnit],
        frontend: &dyn LanguageFrontend,
        library_exists: LibraryExists<'_>,
    ) -> Result<Vec<ApiType>, ApiSurfaceError>;
}
