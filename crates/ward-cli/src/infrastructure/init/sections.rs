//! Writes Ward-owned sections into files, and reads the files they go into.

use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::init::{update, ConfigurationStorage, InitFiles, OwnedSection, OwnedSectionChange, OwnedSectionGeneration};
use std::fs;
use std::path::Path;

const DETAIL: &str = "Ward section";

#[derive(Default)]
pub struct FileConfigurationStorage;

impl ConfigurationStorage for FileConfigurationStorage {
    fn read(&self, file: &Path) -> Option<String> {
        fs::read_to_string(file).ok()
    }
}

impl InitFiles for FileConfigurationStorage {
    fn write(&self, file: &Path, content: &str) -> Result<(), String> {
        fs::write(file, content).map_err(|error| format!("Could not write {}: {error}", file.display()))
    }

    fn restore(&self, file: &Path, original: Option<&str>) -> Result<(), String> {
        restore_file(file, original)
    }

    fn remove_tree(&self, directory: &Path) -> Result<(), String> {
        fs::remove_dir_all(directory).map_err(|error| format!("Could not remove {}: {error}", directory.display()))
    }
}

/// Puts `original` back in `file`, or removes the file the run created when there was none.
pub(super) fn restore_file(file: &Path, original: Option<&str>) -> Result<(), String> {
    let restored = match original {
        Some(text) => fs::write(file, text),
        None => fs::remove_file(file).or_else(|error| if error.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(error) }),
    };
    restored.map_err(|error| format!("Could not restore {}: {error}", file.display()))
}

#[derive(Default)]
pub struct OwnedSectionWriter;

fn read(file: &Path) -> Result<String, String> {
    if !file.exists() {
        return Ok(String::new());
    }
    fs::read_to_string(file).map_err(|_| format!("Could not read {}", file.display()))
}

impl OwnedSectionGeneration for OwnedSectionWriter {
    fn plan(&self, section: &OwnedSection) -> Result<PlannedFileChange, String> {
        let file = section.file.clone();
        let original = read(&file)?;
        let Some(updated) = update(section, &original) else {
            return Ok(PlannedFileChange { file, action: FileAction::Conflict, details: vec![section.conflict()] });
        };
        let action = if !file.exists() {
            FileAction::Create
        } else if updated == original {
            return Ok(PlannedFileChange::new(file, FileAction::Unchanged));
        } else {
            FileAction::Modify
        };
        Ok(PlannedFileChange { file, action, details: vec![DETAIL.to_owned()] })
    }

    fn apply(&self, section: &OwnedSection) -> Result<OwnedSectionChange, String> {
        let file = section.file.clone();
        let existed = file.exists();
        let original = read(&file)?;
        let updated = update(section, &original).ok_or_else(|| section.conflict())?;
        if existed && updated == original {
            return Ok(OwnedSectionChange { file, existed: true, previous: original, changed: false });
        }
        let write = || -> std::io::Result<()> {
            if let Some(parent) = std::path::absolute(&file)?.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&file, &updated)
        };
        write().map_err(|_| format!("Could not write {}", file.display()))?;
        log::info!("event=init-owned-section status=written existed={existed}");
        Ok(OwnedSectionChange { file, existed, previous: original, changed: true })
    }

    fn rollback(&self, change: &OwnedSectionChange) -> Result<(), String> {
        if !change.changed {
            return Ok(());
        }
        let restored = if change.existed { fs::write(&change.file, &change.previous) } else { fs::remove_file(&change.file).or_else(|error| if error.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(error) }) };
        restored.map_err(|_| format!("Could not restore {}", change.file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn plans_applies_and_rolls_back() {
        let dir = std::env::temp_dir().join(format!("ward-sections-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        let section = OwnedSection { file: dir.join("sub/f"), begin: "# b".to_owned(), end: "# e".to_owned(), body: "x\n".to_owned(), whole_file: false };
        let writer = OwnedSectionWriter;
        assert_eq!(writer.plan(&section).unwrap().action, FileAction::Create);
        let change = writer.apply(&section).unwrap();
        assert_eq!(writer.plan(&section).unwrap().action, FileAction::Unchanged);
        assert!(!writer.apply(&section).unwrap().changed);
        writer.rollback(&change).unwrap();
        assert!(!section.file.exists());
        fs::write(&section.file, "# e\n").unwrap();
        assert_eq!(writer.plan(&section).unwrap().action, FileAction::Conflict);
        assert!(writer.apply(&section).is_err());
        assert_eq!(FileConfigurationStorage.read(&PathBuf::from("/nonexistent/ward.toml")), None);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    }

    #[test]
    fn restoring_puts_the_original_text_back_or_removes_the_file_the_run_created() {
        let dir = std::env::temp_dir().join(format!("ward-restore-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f");
        fs::write(&file, "changed").unwrap();
        FileConfigurationStorage.restore(&file, Some("original")).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "original");
        FileConfigurationStorage.restore(&file, None).unwrap();
        assert!(!file.exists());
        FileConfigurationStorage.restore(&file, None).expect("a file that is already gone is restored");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_restored_names_it_in_the_error() {
        let dir = std::env::temp_dir().join(format!("ward-restore-failure-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(dir.join("folder")).unwrap();
        let removal = restore_file(&dir.join("folder"), None).unwrap_err();
        assert!(removal.starts_with(&format!("Could not restore {}", dir.join("folder").display())), "{removal}");
        let write = restore_file(&dir.join("absent/f"), Some("x")).unwrap_err();
        assert!(write.starts_with("Could not restore "), "{write}");
        fs::remove_dir_all(dir).unwrap();
    }
}
