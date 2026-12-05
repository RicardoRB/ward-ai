//! The adapters of `ward init`: the files it reads and writes.

mod python;
mod sections;

pub use python::PythonSetup;
pub use sections::{FileConfigurationStorage, OwnedSectionWriter};
