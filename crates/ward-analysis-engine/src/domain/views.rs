//! What the frontend of a language derives from a unit besides its tree.
use std::collections::BTreeSet;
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

/// The views of one unit that its frontend provides.
#[derive(Clone, Default)]
pub struct UnitViews {
    /// The scopes, when the frontend provides them.
    pub scopes: Option<ScopeView>,
    /// The control-flow graphs, when the frontend provides them.
    pub flow: Option<FlowView>,
}
