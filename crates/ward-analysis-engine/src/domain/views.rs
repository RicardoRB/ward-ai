//! What the frontend of a language derives from a unit besides its tree.
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::ScopeAnalysis;
use ward_analysis_api::domain::scope::UnitScopes;

/// The scopes of a unit and the analysis that built them.
#[derive(Clone)]
pub struct ScopeView {
    scopes: Arc<UnitScopes>,
    analysis: Arc<dyn ScopeAnalysis>,
}

impl ScopeView {
    /// A view of `scopes`, built by `analysis`.
    #[must_use]
    pub fn new(scopes: Arc<UnitScopes>, analysis: Arc<dyn ScopeAnalysis>) -> Self {
        Self { scopes, analysis }
    }

    /// The scopes without builtin names.
    #[must_use]
    pub fn scopes(&self) -> &UnitScopes {
        &self.scopes
    }

    /// The scopes with the builtin names of `environments` declared.
    #[must_use]
    pub fn scopes_in(&self, environments: &BTreeSet<String>) -> UnitScopes {
        self.scopes
            .with_builtins(&self.analysis.builtins(environments))
    }

    /// Whether the JSX of `unit`, whose tree is `tree`, creates DOM elements, not elements of a
    /// virtual DOM.
    #[must_use]
    pub fn creates_dom_from_jsx(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool {
        self.analysis.creates_dom_from_jsx(unit, tree)
    }

    /// The base classes of the classes of the project, by class name.
    #[must_use]
    pub fn project_class_bases(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        self.analysis.project_class_bases()
    }

    /// The module names each directory of the project offers, by directory.
    #[must_use]
    pub fn project_modules(&self) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
        self.analysis.project_modules()
    }
}

/// The control-flow graphs of the bodies of a unit.
#[derive(Debug, Clone, Default)]
pub struct FlowView {
    /// One graph for each body.
    pub graphs: Vec<ControlFlowGraph>,
    /// The graphs of the files the unit depends on, directly or not, when the engine was given the
    /// dependency analysis of the language.
    pub related: crate::domain::flow::RelatedGraphs,
    /// The files the unit depends on that parsed, with their trees, in path order; empty when
    /// `related` is.
    pub files: std::sync::Arc<[Arc<RelatedFile>]>,
    /// What the taint rules of this unit compute from its graphs alone, built once for all of them.
    pub taint: std::sync::Arc<crate::domain::flow::taint::FileShared>,
}

/// A file a unit depends on, with its syntax tree.
#[derive(Debug, Clone)]
pub struct RelatedFile {
    /// The file.
    pub unit: SourceUnit,
    /// Its syntax tree.
    pub tree: SyntaxNode,
}

/// What several checks compute alike from one unit, such as a solved data flow, computed by the
/// first of them; it lives as long as the views of the unit.
#[derive(Clone, Default)]
pub struct SharedWork {
    done: RefCell<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>,
}

impl SharedWork {
    /// The work named by its type `T`: that of an earlier check of the unit, else what `compute`
    /// gives. Checks that share a `T` must compute it from the same inputs: the tree, the views and
    /// the facts of one [`FactNeed`](crate::domain::rule::FactNeed).
    pub fn once<T: Any + Send + Sync>(&self, compute: impl FnOnce() -> T) -> Arc<T> {
        let known = self.done.borrow().get(&TypeId::of::<T>()).cloned();
        if let Some(done) = known.and_then(|done| done.downcast::<T>().ok()) {
            return done;
        }
        let fresh = Arc::new(compute());
        let shared: Arc<dyn Any + Send + Sync> = Arc::<T>::clone(&fresh);
        self.done.borrow_mut().insert(TypeId::of::<T>(), shared);
        fresh
    }
}

/// The views of one unit that its frontend provides.
#[derive(Clone, Default)]
pub struct UnitViews {
    /// The scopes, when the frontend provides them.
    pub scopes: Option<ScopeView>,
    /// The control-flow graphs, when the frontend provides them.
    pub flow: Option<FlowView>,
    /// What the checks of the unit share.
    pub work: SharedWork,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_of_a_type_is_done_by_its_first_check_only() {
        let work = SharedWork::default();
        assert_eq!(*work.once(|| 1_u8), 1);
        assert_eq!(*work.once(|| -> u8 { panic!("computed twice") }), 1);
        assert_eq!(*work.once(|| "other work"), "other work");
        assert_eq!(*SharedWork::default().once(|| 2_u8), 2, "another unit computes its own");
    }
}
