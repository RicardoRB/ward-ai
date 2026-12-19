//! Decorators that remember what a port answered for a file, so a file is analysed once.

use super::digest::sha256;
use crate::domain::ir::{SourceUnit, Span, SyntaxNode};
use crate::domain::port::{ProjectContext, ScopeAnalysis, TypeFacts};
use crate::domain::scope::UnitScopes;
use crate::domain::types::{FactKind, ProjectProperties, TypeRef, UnitTypeFacts};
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

    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        self.delegate.project_class_bases()
    }

    fn project_modules(&self) -> BTreeMap<String, BTreeSet<String>> {
        self.delegate.project_modules()
    }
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

    fn project_class_bases(&self) -> BTreeMap<String, Vec<String>> {
        self.delegate.project_class_bases()
    }

    fn project_modules(&self) -> BTreeMap<String, BTreeSet<String>> {
        self.delegate.project_modules()
    }
}

/// A [`TypeFacts`] that asks once for the same path, text, classpath, spans and kinds.
pub struct CachedTypeFacts {
    delegate: Arc<dyn TypeFacts>,
    classpath_hash: String,
    answers: Mutex<HashMap<String, Arc<UnitTypeFacts>>>,
}

impl CachedTypeFacts {
    /// A cache in front of `delegate`, for the classpath with this hash.
    #[must_use]
    pub fn new(delegate: Arc<dyn TypeFacts>, classpath_hash: impl Into<String>) -> Self {
        Self {
            delegate,
            classpath_hash: classpath_hash.into(),
            answers: Mutex::new(HashMap::new()),
        }
    }
}

impl TypeFacts for CachedTypeFacts {
    fn facts_of(
        &self,
        unit: &SourceUnit,
        spans: &[Span],
        kinds: &BTreeSet<FactKind>,
    ) -> Arc<UnitTypeFacts> {
        let key = format!(
            "{}|{}|{}|{spans:?}|{kinds:?}",
            unit.path(),
            sha256(unit.text()),
            self.classpath_hash
        );
        remembered(&self.answers, key, || self.delegate.facts_of(unit, spans, kinds))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let scoped = self.delegate.for_project(project)?;
        Some(Arc::new(Self::new(scoped, self.classpath_hash.clone())))
    }

    fn project_digest(&self) -> String {
        self.delegate.project_digest()
    }

    fn prefetch(&self) {
        self.delegate.prefetch();
    }

    fn prefetch_missed(&self, missed: &[&SourceUnit]) {
        self.delegate.prefetch_missed(missed);
    }

    fn unit_digest(&self, unit: &SourceUnit) -> String {
        self.delegate.unit_digest(unit)
    }

    fn reference_conversion(&self, from: &TypeRef, to: &TypeRef) -> Option<bool> {
        self.delegate.reference_conversion(from, to)
    }

    fn project_properties(&self, unit: &SourceUnit) -> Option<ProjectProperties> {
        self.delegate.project_properties(unit)
    }
}
