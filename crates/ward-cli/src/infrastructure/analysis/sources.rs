//! Reads the source files of the project working tree, skipping build output, hidden folders and
//! the files that Git ignores.

use crate::application::analysis::SourceUnits;
use crate::domain::config::WardError;
use crate::domain::process::CommandExecutor;
use crate::infrastructure::format::{git_ignored, skips_directory};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};

pub struct FileSystemSourceUnits {
    executor: Rc<dyn CommandExecutor>,
}

impl FileSystemSourceUnits {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> FileSystemSourceUnits {
        FileSystemSourceUnits { executor }
    }
}

impl SourceUnits for FileSystemSourceUnits {
    fn read(&self, root: &Path, languages: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError> {
        let mut units = Vec::new();
        if !languages.is_empty() {
            let ignored = git_ignored(self.executor.as_ref(), root);
            walk(root, root, languages, &ignored, &mut units)
                .map_err(|_| WardError::new(format!("Could not list the source files under {}.", root.display())))?;
        }
        units.sort_by(|left, right| left.path().cmp(right.path()));
        Ok(units)
    }
}

fn walk(root: &Path, directory: &Path, languages: &[AnalysisLanguage], ignored: &BTreeSet<String>, units: &mut Vec<SourceUnit>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if !skips_directory(&name) && !ignored.contains(&format!("{relative}/")) {
                walk(root, &path, languages, ignored, units)?;
            }
        } else if let Some(language) = language_of(&name).filter(|language| languages.contains(language)) {
            add(&path, &relative, language, ignored, units);
        }
    }
    Ok(())
}

/// A file that cannot be read as text is left out, as the 0.12.x reader does.
fn add(path: &Path, relative: &str, language: AnalysisLanguage, ignored: &BTreeSet<String>, units: &mut Vec<SourceUnit>) {
    if ignored.contains(relative) || !path.is_file() {
        return;
    }
    match fs::read_to_string(path) {
        Ok(text) => match SourceUnit::new(relative, language, &text) {
            Ok(unit) => units.push(unit),
            Err(_) => log::debug!("event=source-skipped reason=invalid"),
        },
        Err(_) => log::debug!("event=source-skipped reason=unreadable"),
    }
}

/// Python, Java, Swift and C# have a frontend in the Rust build so far; each caller picks its languages.
fn language_of(file_name: &str) -> Option<AnalysisLanguage> {
    let (_, extension) = file_name.rsplit_once('.')?;
    match extension.to_lowercase().as_str() {
        "py" => Some(AnalysisLanguage::Python),
        "java" => Some(AnalysisLanguage::Java),
        "swift" => Some(AnalysisLanguage::Swift),
        "cs" => Some(AnalysisLanguage::CSharp),
        _ => None,
    }
}
