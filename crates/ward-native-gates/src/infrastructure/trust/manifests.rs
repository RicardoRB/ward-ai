//! Reads the manifest a finding points at.

use crate::domain::trust::ManifestTexts;
use std::path::Path;

pub struct FileManifestTexts;

impl ManifestTexts for FileManifestTexts {
    fn read(&self, root: &Path, file: &str) -> Option<String> {
        std::fs::read_to_string(root.join(file)).ok()
    }
}
