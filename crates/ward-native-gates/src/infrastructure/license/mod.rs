//! The bundled SPDX data and the readers of declared licenses.

mod bundled;
mod cargo;
mod node;
mod nuget;
mod pom;
mod python;
mod project_name;
mod swift;

pub use bundled::{BundledLicenseCatalog, BundledLicenseTexts};
pub use cargo::CargoLicenseMetadata;
pub use node::NodeLicenseMetadata;
pub use nuget::NugetLicenseMetadata;
pub use pom::PomLicenseMetadata;
pub use python::PythonLicenseMetadata;
pub use project_name::BuildFileProjectName;
pub use swift::SwiftLicenseMetadata;
