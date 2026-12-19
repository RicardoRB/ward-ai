//! Reads the rule configuration file (`ward-rules.toml`) of a project.

use crate::application::analysis::{ArchitectureFile, RuleConfigurationFiles};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use crate::domain::config::{ConfigurationReader, WardError};
use crate::domain::format::{FormatExclusions, FormatTarget};
use ward_analysis_engine::application::selection::{DEFAULT_NAME, GlobalExcludes, RuleConfigFile};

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

/// `ward format` leaves out the files of `[exclude] paths` in the rules file of the project's
/// `ward` gate: the `rules-file` of the first enabled `ward` check of `ward.toml`, else `ward-rules.toml`.
pub struct RuleFileFormatExclusions {
    configurations: Box<dyn ConfigurationReader>,
}

impl RuleFileFormatExclusions {
    pub fn new(configurations: Box<dyn ConfigurationReader>) -> Self {
        Self { configurations }
    }

    fn rules_file(&self, root: &Path) -> Result<Option<String>, WardError> {
        let file = root.join("ward.toml");
        if !file.is_file() {
            return Ok(None);
        }
        let configuration = self.configurations.read(&file)?;
        let rules_file = configuration.checks.iter().find(|check| check.enabled && check.gate_type == "ward").and_then(|check| check.analysis.rules_file.clone());
        log::debug!("event=format-rules-file custom={}", rules_file.is_some());
        Ok(rules_file)
    }
}

impl FormatExclusions for RuleFileFormatExclusions {
    fn retain(&self, root: &Path, targets: Vec<FormatTarget>) -> Result<Vec<FormatTarget>, WardError> {
        let Some(file) = FileSystemRuleConfigurations.read(root, self.rules_file(root)?.as_deref()) else {
            return Ok(targets);
        };
        let excludes = GlobalExcludes::of(&file).map_err(|problems| WardError::new(problems.join("\n")))?;
        if excludes.is_empty() {
            return Ok(targets);
        }
        Ok(targets.into_iter().filter(|target| !excludes.excludes(&target.relative_path)).collect())
    }
}
