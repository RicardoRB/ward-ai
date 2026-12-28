//! Decorators that remember what a port answered for a file, so a file is analysed once.

use super::digest::sha256;
use crate::domain::ir::{SourceUnit, SyntaxNode};
use crate::domain::port::{ProjectContext, ScopeAnalysis};
use crate::domain::scope::UnitScopes;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

fn remembered<T>(
    answers: &Mutex<HashMap<String, Arc<T>>>,
    key: String,
    compute: impl FnOnce() -> Arc<T>,
) -> Arc<T> {
    if let Some(known) = answers.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return Arc::clone(known);
    }
    let fresh = compute();
    answers
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, Arc::clone(&fresh));
    fresh
}

/// The members of a [`ScopeAnalysis`] that a memory in front of `self.delegate` hands on as they
/// are; `for_project` puts a fresh memory of the same kind in front of the project's analysis.
macro_rules! delegate_project_queries {
    () => {
        fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
            self.delegate.builtins(environments)
        }

        fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ScopeAnalysis>> {
            let scoped = self.delegate.for_project(project)?;
            Some(Arc::new(Self::new(scoped)))
        }

        fn project_digest(&self) -> String {
            self.delegate.project_digest()
        }

        fn creates_dom_from_jsx(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool {
            self.delegate.creates_dom_from_jsx(unit, tree)
        }

        fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
            self.delegate.project_class_bases()
        }

        fn project_modules(&self) -> BTreeMap<String, BTreeSet<String>> {
            self.delegate.project_modules()
        }
    };
}

/// A [`ScopeAnalysis`] that builds the scopes of a file once, for the same language, path and text.
pub struct CachedScopes {
    delegate: Arc<dyn ScopeAnalysis>,
    built: Mutex<HashMap<String, Arc<UnitScopes>>>,
}

impl CachedScopes {
    /// A cache in front of `delegate`.
    #[must_use]
    pub fn new(delegate: Arc<dyn ScopeAnalysis>) -> Self {
        Self {
            delegate,
            built: Mutex::new(HashMap::new()),
        }
    }
}

impl ScopeAnalysis for CachedScopes {
    fn analyze(&self, unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let key = format!("{:?}|{}|{}", unit.language(), unit.path(), sha256(unit.text()));
        remembered(&self.built, key, || self.delegate.analyze(unit, tree))
    }

    delegate_project_queries!();
}

/// A [`ScopeAnalysis`] that remembers the scopes it built last on each thread, so two analyses of
/// the same file in a row (the scope rules, then the flow lowering) build them once; unlike
/// [`CachedScopes`] it holds one file per thread, not every file of the run.
pub struct LastScopes {
    delegate: Arc<dyn ScopeAnalysis>,
    last: Mutex<HashMap<std::thread::ThreadId, (String, Arc<UnitScopes>)>>,
}

impl LastScopes {
    /// A memory of one file per thread in front of `delegate`.
    #[must_use]
    pub fn new(delegate: Arc<dyn ScopeAnalysis>) -> Self {
        Self {
            delegate,
            last: Mutex::new(HashMap::new()),
        }
    }
}

impl ScopeAnalysis for LastScopes {
    fn analyze(&self, unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let key = format!("{:?}|{}|{}", unit.language(), unit.path(), sha256(unit.text()));
        let thread = std::thread::current().id();
        let known = self.last.lock().unwrap_or_else(PoisonError::into_inner).get(&thread).cloned();
        if let Some((_, scopes)) = known.filter(|(last, _)| *last == key) {
            return scopes;
        }
        let fresh = self.delegate.analyze(unit, tree);
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(thread, (key, Arc::clone(&fresh)));
        fresh
    }

    delegate_project_queries!();
}
