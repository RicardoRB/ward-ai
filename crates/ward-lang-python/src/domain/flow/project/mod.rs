//! What the files of a project declare for each other: exception classes, enum classes and the
//! functions that never return. `scan` finds them with fixed points over the facts of the files;
//! `files` loads those facts, from the cache of the run where it can (#1406).

mod facts;
mod files;
mod scan;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;

pub use facts::{Declared, UnitFacts, Words};
pub(crate) use files::ProjectFiles;

const ALIAS: &str = "=";

/// How the facts of a file are kept in the cache of a run.
pub trait FactEntries: Debug + Send + Sync {
    /// The key of the facts of the file at `path` that holds `text`.
    fn key(&self, path: &str, text: &str) -> String;

    /// The text of the entry of `facts`.
    fn encode(&self, facts: &UnitFacts) -> String;

    /// The facts in `text`; none when `text` is not exactly one entry.
    fn decode(&self, text: &str) -> Option<UnitFacts>;
}

/// The classes of a project: the dotted names of their bases by dotted name. A name through which
/// a class is only re-exported has one base that starts with `=` and names the class.
pub type ProjectClasses = BTreeMap<String, Vec<String>>;

/// The class that `id` names, following the re-exports of the project.
#[must_use]
pub fn canonical(classes: &ProjectClasses, id: &str) -> String {
    let mut current = id.to_owned();
    for _ in 0..=classes.len() {
        let Some(target) = alias_target(classes.get(&current)) else {
            return current;
        };
        current = target;
    }
    current
}

/// The bases of the class that `id` names, following a re-export.
#[must_use]
pub fn bases_of(classes: &ProjectClasses, id: &str) -> Vec<String> {
    classes
        .get(&canonical(classes, id))
        .cloned()
        .unwrap_or_default()
}

/// A value that changes when a class, a base or a re-export of the project changes.
#[must_use]
pub fn digest(classes: &ProjectClasses) -> String {
    classes
        .iter()
        .map(|(name, bases)| format!("{name}={}", bases.join(",")))
        .collect::<Vec<_>>()
        .join("\n")
}

fn alias_target(bases: Option<&Vec<String>>) -> Option<String> {
    match bases?.as_slice() {
        [only] => only.strip_prefix(ALIAS).map(str::to_owned),
        _ => None,
    }
}

/// The full dotted name `name` stands for through the imports, when its root is imported.
#[must_use]
pub fn qualify(name: &str, imports: &HashMap<String, String>) -> Option<String> {
    qualified(name, |root| imports.get(root))
}

/// `name` with its first segment replaced by what `imported` says it stands for.
fn qualified<'m>(name: &str, imported: impl FnOnce(&str) -> Option<&'m String>) -> Option<String> {
    let dot = name.find('.');
    let module = imported(dot.map_or(name, |at| &name[..at]))?;
    Some(dot.map_or_else(|| module.clone(), |at| format!("{module}{}", &name[at..])))
}
