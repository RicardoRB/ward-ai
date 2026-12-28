//! Reports a local binding that one module exports under two or more names, as knip reports
//! duplicate exports: `export { a, a as b }`. The first export of a binding is kept; each later
//! export under another name is reported. A default export is not counted: a binding exported under
//! its own name and as `default` (`export { a, a as default }`) is the deliberate named-plus-default
//! idiom, so it is not a duplicate.
//!
//! shortcut: groups exports by local name within one module, so a declared export (`export const
//! a`) that is also listed under another name is not reported; upgrade by resolving declarations
//! into the same binding.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported;
use crate::domain::project::aliases::ExportAlias;
use std::collections::BTreeMap;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const DEFAULT: &str = "default";

/// The check; `{value}` of the message is the local name.
#[derive(Debug, Clone)]
pub struct DuplicateExportCheck {
    message: String,
}

impl DuplicateExportCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> OverFacts<Self> {
        OverFacts(Self { message })
    }

    fn duplicates(&self, path: &str, aliases: &[ExportAlias], found: &mut Vec<ProjectMatch>) {
        let mut by_local: Vec<(String, Vec<ExportAlias>)> = Vec::new();
        for alias in aliases.iter().filter(|alias| alias.exported != DEFAULT).cloned() {
            match by_local.iter_mut().find(|(local, _)| *local == alias.local) {
                Some((_, group)) => group.push(alias),
                None => by_local.push((alias.local.clone(), vec![alias])),
            }
        }
        for (_, exports) in by_local {
            let first = &exports[0];
            for later in exports.iter().skip(1) {
                if later.exported != first.exported {
                    found.push(reported(path, later.span, &self.message, &later.local));
                }
            }
        }
    }
}

impl FactsCheck for DuplicateExportCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, _files: &ProjectFiles) -> Vec<ProjectMatch> {
        let mut found = Vec::new();
        for (path, file) in facts {
            self.duplicates(path, &file.aliases, &mut found);
        }
        found
    }
}
