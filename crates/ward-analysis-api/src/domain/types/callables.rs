//! The functions and constructors that the files of a project declare, by what holds them, so that
//! a call into another file can be read against its parameters.

use super::unit::UnitTypeFacts;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// One parameter as it is declared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredParameter {
    pub name: String,
    pub vararg: bool,
    pub default: bool,
}

/// A function or constructor that other files can call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredCallable {
    /// The package of a top-level function, or the full name of the class of a member.
    pub holder: String,
    /// The name of the function; `<init>` for a constructor.
    pub name: String,
    /// Whether it is a top-level extension function.
    pub extension: bool,
    pub parameters: Vec<DeclaredParameter>,
}

impl DeclaredCallable {
    /// The name that a file has to write to ask for the callable `name` of `holder`: the name of
    /// the class for a constructor, else `name`.
    #[must_use]
    pub fn asked_name<'a>(holder: &'a str, name: &'a str) -> &'a str {
        if name == "<init>" { holder.rsplit('.').next().unwrap_or(holder) } else { name }
    }
}

/// The callables of a project as one file may ask for them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AskableCallables {
    project: Arc<ProjectCallables>,
    /// The names the file writes. No other callable is answered, so what a file is told depends on
    /// the callables of these names alone.
    written: Arc<BTreeSet<String>>,
}

/// The callables of a project.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ProjectCallables {
    by_holder: BTreeMap<String, BTreeMap<String, Vec<DeclaredCallable>>>,
}

impl ProjectCallables {
    #[must_use]
    pub fn new(callables: impl IntoIterator<Item = DeclaredCallable>) -> Self {
        let mut by_holder: BTreeMap<String, BTreeMap<String, Vec<DeclaredCallable>>> = BTreeMap::new();
        for callable in callables {
            by_holder.entry(callable.holder.clone()).or_default().entry(callable.name.clone()).or_default().push(callable);
        }
        Self { by_holder }
    }

    /// The callables `name` that `holder` declares.
    #[must_use]
    pub fn named(&self, holder: &str, name: &str) -> &[DeclaredCallable] {
        self.by_holder.get(holder).and_then(|names| names.get(name)).map_or(&[], Vec::as_slice)
    }
}

impl UnitTypeFacts {
    /// These facts, knowing what the files of the project declare under the names in `written`,
    /// those the file writes.
    #[must_use]
    pub fn with_callables(mut self, project: Arc<ProjectCallables>, written: Arc<BTreeSet<String>>) -> Self {
        self.callables = Some(AskableCallables { project, written });
        self
    }

    /// The callables `name` of the files of the project that `holder` declares; none when the file
    /// does not write the name that asks for them.
    #[must_use]
    pub fn callables(&self, holder: &str, name: &str) -> &[DeclaredCallable] {
        let asked = self.callables.as_ref().filter(|askable| askable.written.contains(DeclaredCallable::asked_name(holder, name)));
        asked.map_or(&[], |askable| askable.project.named(holder, name))
    }
}
