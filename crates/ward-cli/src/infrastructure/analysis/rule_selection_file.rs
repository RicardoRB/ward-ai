//! `ward-rules.toml` as text on disk: read as is, written through a temporary file and a rename.

use crate::infrastructure::best_effort::best_effort;
use crate::application::rules::RuleSelectionStore;
use crate::domain::config::WardError;
use ward_analysis_engine::application::selection::DEFAULT_NAME;
use std::fs;
use std::path::Path;

const TEMP_NAME: &str = ".ward-rules.tmp";

#[derive(Default)]
pub struct FileRuleSelection;

impl RuleSelectionStore for FileRuleSelection {
    fn read(&self, root: &Path) -> Result<Option<String>, WardError> {
        let file = root.join(DEFAULT_NAME);
        if !file.is_file() {
            return Ok(None);
        }
        fs::read_to_string(&file).map(Some).map_err(|_| WardError(format!("{DEFAULT_NAME} could not be read")))
    }

    fn save(&self, root: &Path, text: &str) -> Result<(), WardError> {
        if let Err(error) = text.parse::<toml::Table>() {
            return Err(WardError(format!("{DEFAULT_NAME}: not valid TOML: {}", error.message())));
        }
        let temp = root.join(TEMP_NAME);
        let written = fs::write(&temp, text).and_then(|()| fs::rename(&temp, root.join(DEFAULT_NAME)));
        written.map_err(|_| {
            best_effort("temporary-file-removal-failed", fs::remove_file(&temp));
            WardError(format!("{DEFAULT_NAME} could not be written"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("ward-selection-{name}-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_saved_selection_is_read_back_as_written_and_leaves_no_temporary_file() {
        let root = project("saved");
        assert_eq!(FileRuleSelection.read(&root).unwrap(), None);
        FileRuleSelection.save(&root, "[rules]\nenabled = [\"a\"]\n").unwrap();
        FileRuleSelection.save(&root, "[rules]\nenabled = [\"b\"]\n").unwrap();
        assert_eq!(FileRuleSelection.read(&root).unwrap().as_deref(), Some("[rules]\nenabled = [\"b\"]\n"));
        assert!(!root.join(TEMP_NAME).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn text_that_is_not_toml_is_refused_and_writes_nothing() {
        let root = project("invalid");
        let error = FileRuleSelection.save(&root, "not = = toml").unwrap_err();
        assert!(error.0.contains("not valid TOML"), "{}", error.0);
        assert!(!root.join(DEFAULT_NAME).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_an_error() {
        let root = project("missing");
        let error = FileRuleSelection.save(&root.join("absent"), "a = 1\n").unwrap_err();
        assert_eq!(error.0, format!("{DEFAULT_NAME} could not be written"));
        fs::remove_dir_all(root).unwrap();
    }
}
