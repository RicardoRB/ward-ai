//! The functions and constructors that the files of a project declare, by what holds them, so that
//! a call into another file can be read against its parameters.

use super::unit::UnitTypeFacts;
use std::collections::BTreeMap;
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
    /// These facts, knowing what the files of the project declare.
    #[must_use]
    pub fn with_callables(mut self, callables: Arc<ProjectCallables>) -> Self {
        self.callables = Some(callables);
        self
    }

    /// The callables `name` of the files of the project that `holder` declares.
    #[must_use]
    pub fn callables(&self, holder: &str, name: &str) -> &[DeclaredCallable] {
        self.callables.as_ref().map_or(&[], |callables| callables.named(holder, name))
    }
}
