//! The type facts of TypeScript and JavaScript files, read natively as 0.12.x `NativeNodeTypeFacts`
//! reads them: the unit is parsed, its names resolve on the scope model, and the declarations of
//! other files, of packages and of the TypeScript library come from their `.d.ts` text. A fact that
//! would need full checking is left out.
mod codec;
mod exprs;
mod facts;
pub mod files;
mod instantiate;
mod literals;
mod locator;
mod members;
mod model;
mod operators;
mod parse;
mod program;
mod read;
mod refs;
mod tree;
mod typer;
mod unit;

pub use program::{Program, ProjectResolver};
pub(crate) use literals::starts_number;
pub(crate) use locator::types_name;

use facts::FactBuilder;
use members::Members;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use typer::Typer;
use unit::UnitModel;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

/// The native facts over the declarations of one project. A unit is answered at a time, as 0.12.x
/// answers under one lock, so that the guards against cycles in name resolution see one query.
pub struct NativeNodeTypeFacts {
    program: Arc<Program>,
    frontend: Arc<dyn LanguageFrontend>,
    scopes: Arc<dyn ScopeAnalysis>,
    lock: Mutex<()>,
    may_be_undefined: IndexOption,
}

/// Whether an element read by index in the file at a path may be `undefined`.
pub type IndexOption = Box<dyn Fn(&str) -> bool + Send + Sync>;

impl NativeNodeTypeFacts {
    /// The facts over `program`, parsing units with `frontend` and resolving their names with
    /// `scopes`.
    #[must_use]
    pub fn new(program: Arc<Program>, frontend: Arc<dyn LanguageFrontend>, scopes: Arc<dyn ScopeAnalysis>) -> Self {
        Self { program, frontend, scopes, lock: Mutex::new(()), may_be_undefined: Box::new(|_| false) }
    }

    /// The facts with `may_be_undefined` read for each unit, as `noUncheckedIndexedAccess` sets it.
    #[must_use]
    pub fn with_index_option(self, may_be_undefined: IndexOption) -> Self {
        Self { may_be_undefined, ..self }
    }
}

impl TypeFacts for NativeNodeTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let node = matches!(unit.language(), AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript);
        if !node || spans.is_empty() || kinds.is_empty() {
            return Arc::new(UnitTypeFacts::default());
        }
        let _one = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let tree = self.frontend.parse(unit).tree;
        let scopes = self.scopes.analyze(unit, &tree);
        let module = self.program.unit_module(unit.path(), read::read(&tree, unit.text()));
        let model = UnitModel::new(&tree, &scopes, module);
        let members = Members::new(Arc::clone(&self.program));
        let typer = Typer::new(&model, &members, (self.may_be_undefined)(unit.path()));
        let builder = FactBuilder::new(&typer, unit.path());
        let facts: BTreeMap<String, _> = spans.iter().filter_map(|span| builder.at(span, kinds).map(|known| (UnitTypeFacts::key(span), known))).collect();
        Arc::new(UnitTypeFacts::new(facts))
    }
}
