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
