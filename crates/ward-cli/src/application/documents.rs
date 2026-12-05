//! The documents generated from the dependency inventory: the SBOM and the license notice.

use crate::domain::project::Project;

/// A generated file and the warnings that go to standard error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub content: String,
    pub warnings: Vec<String>,
}

/// The port of `ward sbom` and `ward licenses`. The error is the message of the command.
pub trait Documents {
    /// The CycloneDX bill of materials of `project`; `name` is the root component name.
    ///
    /// # Errors
    /// Fails when the dependency inventory cannot be produced.
    fn sbom(&self, project: &Project, scopes: &[String], name: Option<&str>) -> Result<Document, String>;

    /// The third-party license notice of `project`.
    ///
    /// # Errors
    /// Fails when the dependency inventory cannot be produced.
    fn notice(&self, project: &Project, scopes: &[String]) -> Result<Document, String>;
}
