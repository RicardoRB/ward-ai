//! The license lookup and the documents and gate built on it.

mod gate;
mod json_tree;
mod notice;
mod sbom;
mod service;

pub use gate::LicenseGate;
pub use json_tree::Json;
pub use notice::NoticeService;
pub use sbom::SbomService;
pub use service::{LicenseService, PackageLicense};

/// A generated file and the warnings that go to standard error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub content: String,
    pub warnings: Vec<String>,
}
