//! Reads the rule configuration file (`ward-rules.toml`) of a project.

use crate::application::analysis::{ArchitectureFile, RuleConfigurationFiles};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use ward_analysis_engine::application::selection::{DEFAULT_NAME, RuleConfigFile};

pub struct FileSystemRuleConfigurations;

impl RuleConfigurationFiles for FileSystemRuleConfigurations {
    fn read(&self, root: &Path, file: Option<&str>) -> Option<RuleConfigFile> {
        let name = file.unwrap_or(DEFAULT_NAME);
        let path = root.join(name);
        if crate::domain::paths::normalize(&path).strip_prefix(crate::domain::paths::normalize(root)).is_err() {
            return Some(RuleConfigFile::unusable(name, "the file must stay inside the project"));
        }
        match fs::read_to_string(&path) {
            Ok(text) => Some(RuleConfigFile::parse(name, &text)),
            Err(error) if error.kind() == ErrorKind::NotFound || path.is_dir() => {
                file.map(|_| RuleConfigFile::unusable(name, "the file does not exist"))
            }
            Err(_) => Some(RuleConfigFile::unusable(name, "the file could not be read")),
        }
    }

    fn architecture(&self, root: &Path, file: Option<&str>) -> Option<ArchitectureFile> {
        super::architecture_file::read(root, file)
    }
}
