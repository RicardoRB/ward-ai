//! The Java sources of a revision or of the working tree: the modules of the build and the files
//! under their main source directories.

use crate::domain::api_compat::{RevisionReadError, main_roots, modules as listed_modules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};

const POM: &str = "pom.xml";
const GRADLE_SCRIPTS: [&str; 2] = ["build.gradle.kts", "build.gradle"];
const GRADLE_SETTINGS: [&str; 2] = ["settings.gradle.kts", "settings.gradle"];
const JAVA: &str = ".java";

/// The files of one tree, read through closures: a revision or the working tree.
pub(super) struct Tree<'a> {
    pub read: &'a dyn Fn(&str) -> Result<Option<String>, RevisionReadError>,
    pub files: &'a dyn Fn(&str) -> Vec<String>,
    /// ` at <ref>` or ` in the working tree`, for the messages.
    pub where_: String,
}

/// The source units and the module directories of a tree.
pub(super) struct Sources {
    pub units: Vec<SourceUnit>,
    pub modules: Vec<String>,
}

fn join(directory: &str, name: &str) -> String {
    if directory.is_empty() { name.to_owned() } else { format!("{directory}/{name}") }
}

impl Tree<'_> {
    fn text(&self, path: &str) -> Result<Option<String>, String> {
        (self.read)(path).map_err(|failed| failed.0)
    }

    fn first(&self, directory: &str, names: &[&str]) -> Result<Option<String>, String> {
        for name in names {
            if let Some(text) = self.text(&join(directory, name))? {
                return Ok(Some(text));
            }
        }
        Ok(None)
    }

    fn has_build_file(&self, module: &str) -> Result<bool, String> {
        Ok(self.text(&join(module, POM))?.is_some() || self.first(module, &GRADLE_SCRIPTS)?.is_some())
    }

    fn modules(&self) -> Result<Vec<String>, String> {
        let mut found = vec![String::new()];
        let mut pending = vec![String::new()];
        while !pending.is_empty() {
            let directory = pending.remove(0);
            let pom = self.text(&join(&directory, POM))?;
            let settings = self.first(&directory, &GRADLE_SETTINGS)?;
            for child in listed_modules(pom.as_deref(), settings.as_deref()) {
                let module = join(&directory, &child);
                if !found.contains(&module) && self.has_build_file(&module)? {
                    found.push(module.clone());
                    pending.push(module);
                }
            }
        }
        Ok(found)
    }

    fn source_files(&self, module: &str) -> Result<Vec<String>, String> {
        let pom = self.text(&join(module, POM))?;
        let gradle = self.first(module, &GRADLE_SCRIPTS)?;
        let mut files = Vec::new();
        for root in main_roots(pom.as_deref(), gradle.as_deref()) {
            let directory = join(module, &root);
            files.extend(
                (self.files)(&directory)
                    .into_iter()
                    .filter(|file| file.ends_with(JAVA))
                    .map(|file| format!("{directory}/{file}")),
            );
        }
        Ok(files)
    }

    pub(super) fn read_sources(&self) -> Result<Sources, String> {
        let modules = self.modules()?;
        let mut files = Vec::new();
        for module in &modules {
            files.extend(self.source_files(module)?);
        }
        files.sort();
        files.dedup();
        let mut units = Vec::new();
        for path in files {
            let text = self
                .text(&path)?
                .ok_or_else(|| format!("Cannot read {path}{}.", self.where_))?;
            let unit = SourceUnit::new(path, AnalysisLanguage::Java, text).map_err(|e| e.to_string())?;
            units.push(unit);
        }
        Ok(Sources { units, modules })
    }
}
