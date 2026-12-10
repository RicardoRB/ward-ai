//! The two documents a comparison reads and the day it is made.
use super::CivilDate;
use crate::domain::document::OpenApiDocument;

/// The two documents a comparison reads and the day it is made.
#[derive(Debug)]
pub struct DocumentPair {
    /// The document at the baseline revision.
    pub base: OpenApiDocument,
    /// The working-tree document.
    pub revision: OpenApiDocument,
    /// The day that sunset dates are measured against.
    pub today: CivilDate,
}

impl DocumentPair {
    /// A pair of documents compared on `today`.
    #[must_use]
    pub fn new(base: OpenApiDocument, revision: OpenApiDocument, today: CivilDate) -> Self {
        Self {
            base,
            revision,
            today,
        }
    }
}
