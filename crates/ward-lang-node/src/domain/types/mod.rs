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
mod uses;

pub use program::{Program, ProjectResolver};
pub(crate) use literals::starts_number;
pub(crate) use locator::{directory_of, relative, types_name};
pub(crate) use program::is_javascript;

use facts::FactBuilder;
use members::Members;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use typer::Typer;
use unit::UnitModel;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

/// The files that the `/// <reference path>` lines of the file at `from`, whose text is `text`,
/// name. A file that declares globals makes the files it references declare them too.
#[must_use]
pub fn path_references(from: &str, text: &str) -> Vec<String> {
    read::references(text).iter().filter_map(|reference| reference.strip_prefix("path:")).map(|value| locator::path_target(from, value)).collect()
}

/// What a [`Program`] keeps of the file of `tree`, whose text is `text`, as bytes: all that the
/// facts of another file read of it. None when a text of it is too long to encode.
pub(crate) fn encoded_declarations(tree: &SyntaxNode, text: &str) -> Option<Vec<u8>> {
    codec::encode(&read::read(tree, text))
}

/// The native facts over the declarations of one project. Units are answered at the same time: they
/// share the declarations of the program, and each thread has its own guards against cycles in name
/// resolution.
pub struct NativeNodeTypeFacts {
    program: Arc<Program>,
    frontend: Arc<dyn LanguageFrontend>,
    scopes: Arc<dyn ScopeAnalysis>,
    may_be_undefined: IndexOption,
}

/// Whether an element read by index in the file at a path may be `undefined`.
pub type IndexOption = Box<dyn Fn(&str) -> bool + Send + Sync>;

impl NativeNodeTypeFacts {
    /// The facts over `program`, parsing units with `frontend` and resolving their names with
    /// `scopes`.
    #[must_use]
    pub fn new(program: Arc<Program>, frontend: Arc<dyn LanguageFrontend>, scopes: Arc<dyn ScopeAnalysis>) -> Self {
        Self { program, frontend, scopes, may_be_undefined: Box::new(|_| false) }
    }

    /// The facts with `may_be_undefined` read for each unit, as `noUncheckedIndexedAccess` sets it.
    #[must_use]
    pub fn with_index_option(self, may_be_undefined: IndexOption) -> Self {
        Self { may_be_undefined, ..self }
    }
}

impl NativeNodeTypeFacts {
    /// Whether there is anything to work out for `unit`.
    fn asks(unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> bool {
        let node = matches!(unit.language(), AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript);
        node && !spans.is_empty() && !kinds.is_empty()
    }

    /// The facts of `kinds` for `spans` of `unit`, read from its `tree`.
    fn read_tree(&self, unit: &SourceUnit, tree: &SyntaxNode, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let scopes = self.scopes.analyze(unit, tree);
        let module = self.program.unit_module(unit.path(), read::read(tree, unit.text()));
        let model = UnitModel::new(tree, &scopes, module);
        let members = Members::new(Arc::clone(&self.program));
        let typer = Typer::new(&model, &members, (self.may_be_undefined)(unit.path()));
        let builder = FactBuilder::new(&typer, unit.path());
        let facts: BTreeMap<String, _> = spans.iter().filter_map(|span| builder.at(span, kinds).map(|known| (UnitTypeFacts::key(span), known))).collect();
        Arc::new(UnitTypeFacts::new(facts))
    }
}

impl TypeFacts for NativeNodeTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        if !Self::asks(unit, spans, kinds) {
            return Arc::default();
        }
        self.read_tree(unit, &self.frontend.parse(unit).tree, spans, kinds)
    }

    fn facts_in(&self, unit: &SourceUnit, tree: &SyntaxNode, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        if !Self::asks(unit, spans, kinds) {
            return Arc::default();
        }
        self.read_tree(unit, tree, spans, kinds)
    }
}
