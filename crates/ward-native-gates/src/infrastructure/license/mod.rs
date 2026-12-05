//! The bundled SPDX data and the readers of declared licenses.

mod bundled;
mod pom;
mod project_name;

pub use bundled::{BundledLicenseCatalog, BundledLicenseTexts};
pub use pom::PomLicenseMetadata;
pub use project_name::JvmProjectName;
