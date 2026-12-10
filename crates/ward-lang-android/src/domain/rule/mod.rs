//! The checks of the Android rules.

mod content;
mod manifest;
mod nodes;
mod references;
mod resources;
mod unused;

pub use content::{ContentDescriptionCheck, HardcodedTextCheck};
pub use manifest::{
    AllowBackupCheck, ApplicationFlagCheck, ExportedComponentCheck, NetworkConfigCleartextCheck,
};
pub use unused::UnusedResourcesCheck;
