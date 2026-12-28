//! Reports a named import of a project file that names nothing the file exports, as Biome reports an
//! unresolved import of a name: `import { fooo } from "./foo"` when `./foo` has no `fooo`. A specifier
//! that resolves to no file is the business of `knip-unresolved`.
//!
//! TypeScript reads the declaration file beside a JavaScript file (`a.d.ts` beside `a.js`) in its
//! place, so what that file exports counts as well.
//!
//! A name counts as exported when it is written anywhere in the file as an identifier or a string
//! (a declaration, a destructuring, a generator, a list entry), so only a name the file never writes
//! is reported. A file with no sound answer is skipped: one that uses CommonJS (`module` or
//! `exports`), writes `export =`, documents a `@typedef` or `@callback` (which export a type to
//! TypeScript importers), or star-re-exports a module that is not a file of the project.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported;
use super::symbols::Project;
use crate::domain::project::modules::STAR_EXPORT;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

/// The extension of a JavaScript file and that of the declaration file that describes it.
const DECLARATION_FILES: [(&str, &str); 4] =
    [(".js", ".d.ts"), (".jsx", ".d.ts"), (".mjs", ".d.mts"), (".cjs", ".d.cts")];

/// The check; `{value}` of the message is the imported name.
#[derive(Debug, Clone)]
pub struct UnresolvedNameCheck {
    message: String,
}

impl UnresolvedNameCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> OverFacts<Self> {
        OverFacts(Self { message })
    }
}

impl FactsCheck for UnresolvedNameCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let project = Project::new(facts, files);
        let mut found = Vec::new();
        for from in facts.keys() {
            for import in project.named_imports(from) {
                let mut seen = BTreeSet::new();
                if Provides::of(&project, import.target, &import.name.member, &mut seen) == Provides::No {
                    found.push(reported(from, import.name.span, &self.message, &import.name.member));
                }
            }
        }
        found
    }
}

/// Whether a file can export a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Provides {
    No,
    Maybe,
}

impl Provides {
    fn of<'t>(project: &Project<'t>, path: &'t str, name: &str, seen: &mut BTreeSet<&'t str>) -> Self {
        if !seen.insert(path) {
            return Self::No;
        }
        match Self::of_file(project, path, name, seen) {
            Self::No => declaration_beside(project, path)
                .map_or(Self::No, |declaration| Self::of(project, declaration, name, seen)),
            Self::Maybe => Self::Maybe,
        }
    }

    /// What the file itself, with its star re-exports, can export.
    fn of_file<'t>(project: &Project<'t>, path: &'t str, name: &str, seen: &mut BTreeSet<&'t str>) -> Self {
        let file = &project.files[path];
        if file.writes(name) || file.opaque {
            log::debug!("event=export_assumed_present file={path} name={name}");
            return Self::Maybe;
        }
        for export in &file.modules.exports {
            let Some(source) = export.name.strip_prefix(STAR_EXPORT) else { continue };
            match project.target(path, source) {
                Some(next) if Self::of(project, next, name, seen) == Self::No => {}
                _ => return Self::Maybe,
            }
        }
        Self::No
    }
}

/// The declaration file beside a JavaScript file.
fn declaration_beside<'t>(project: &Project<'t>, path: &str) -> Option<&'t str> {
    DECLARATION_FILES.iter().find_map(|(script, declaration)| {
        let beside = format!("{}{declaration}", path.strip_suffix(script)?);
        project.files.get_key_value(&beside).map(|(key, _)| key.as_str())
    })
}
