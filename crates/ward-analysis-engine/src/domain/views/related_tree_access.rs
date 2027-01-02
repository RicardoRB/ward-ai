//! A check reaches the files around its unit only through the accessors of the views, and each
//! accessor that hands out something of another file notes it in the read log, so that verify mode
//! compares it with the key of the unit (see `crate::domain::reads`). What a related file holds is
//! sealed in `related_files::sealed`, so an accessor outside it cannot skip the log. These tests fail
//! when the views get a new accessor or field: note what it hands out of another file, add the
//! comparison with the key, then add it here.

use super::{FlowView, UnitViews};
use std::sync::Arc;

/// Every public item of `views.rs`.
const VIEWS: [&str; 22] = [
    "pub use related_files::{RelatedFile, RelatedFiles};",
    "pub struct ScopeView",
    "pub fn new(scopes: Arc<UnitScopes>, analysis: Arc<dyn ScopeAnalysis>) -> Self",
    "pub(crate) fn logged(mut self, log: &ReadLog) -> Self",
    "pub fn scopes(&self) -> &UnitScopes",
    "pub fn scopes_in(&self, environments: &BTreeSet<String>) -> UnitScopes",
    "pub fn creates_dom_from_jsx(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool",
    "pub fn project_class_bases(&self) -> std::collections::BTreeMap<String, Vec<String>>",
    "pub fn project_modules(&self) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>>",
    "pub struct FlowView",
    "pub graphs: Vec<ControlFlowGraph>",
    "pub related: crate::domain::flow::RelatedGraphs",
    "pub files: RelatedFiles",
    "pub taint: std::sync::Arc<crate::domain::flow::taint::FileShared>",
    "pub(crate) fn is_comment(node: &SyntaxNode) -> bool",
    "pub struct SharedWork",
    "pub fn once<T: Any + Send + Sync>(&self, compute: impl FnOnce() -> T) -> Arc<T>",
    "pub struct UnitViews",
    "pub scopes: Option<ScopeView>",
    "pub flow: Option<FlowView>",
    "pub work: SharedWork",
    "pub types: Option<Arc<dyn TypeFacts>>",
];

/// Every public item of the related files.
const RELATED_FILES: [&str; 14] = [
    "pub struct RelatedFile",
    "pub fn new(unit: SourceUnit, frontend: Arc<dyn LanguageFrontend>) -> Self",
    "pub fn declaring(mut self, summarizer: Arc<dyn FileSummarizer>) -> Self",
    "pub struct RelatedFiles",
    "pub fn len(&self) -> usize",
    "pub fn is_empty(&self) -> bool",
    "pub fn paths(&self) -> impl Iterator<Item = &str>",
    "pub fn language(&self, at: usize) -> AnalysisLanguage",
    "pub fn declared_names(&self, at: usize) -> BTreeSet<String>",
    "pub fn units(&self) -> impl Iterator<Item = &SourceUnit>",
    "pub fn tree(&self, at: usize) -> &SyntaxNode",
    "pub(crate) fn read_a_tree(&self) -> bool",
    "pub(crate) fn logged(mut self, log: &ReadLog) -> Self",
    "pub(crate) fn moved(&self) -> Self",
];

/// Every public item of the sealed part of a related file.
const SEALED: [&str; 12] = [
    "pub(super) struct Content",
    "pub(super) fn new(unit: SourceUnit, frontend: Arc<dyn LanguageFrontend>) -> Self",
    "pub(super) fn declare_with(&mut self, summarizer: Arc<dyn FileSummarizer>)",
    "pub(super) fn held_tree(&self) -> Arc<SyntaxNode>",
    "pub(super) struct Held",
    "pub(super) fn new(file: Arc<RelatedFile>) -> Self",
    "pub(super) fn path(&self, log: &ReadLog) -> &str",
    "pub(super) fn unit(&self, log: &ReadLog) -> &SourceUnit",
    "pub(super) fn language(&self, log: &ReadLog) -> AnalysisLanguage",
    "pub(super) fn declared_names(&self, log: &ReadLog) -> BTreeSet<String>",
    "pub(super) fn tree(&self, log: &ReadLog) -> &SyntaxNode",
    "pub(super) fn moved(&self) -> Self",
];

/// Every public item of the related graphs.
const RELATED_GRAPHS: [&str; 8] = [
    "pub struct RelatedGraphs",
    "pub fn new(graphs: Vec<ControlFlowGraph>) -> Self",
    "pub fn around(all: Arc<[ControlFlowGraph]>, skipped: std::ops::Range<usize>) -> Self",
    "pub(crate) fn logged(mut self, log: &ReadLog) -> Self",
    "pub fn iter(&self) -> impl Iterator<Item = &ControlFlowGraph> + Clone",
    "pub fn len(&self) -> usize",
    "pub fn is_empty(&self) -> bool",
    "pub fn parts(&self) -> (&Arc<[ControlFlowGraph]>, std::ops::Range<usize>)",
];

/// The public items of `source`, its tests left out.
fn public(source: &str) -> Vec<&str> {
    let code = source.split("#[cfg(test)]\nmod ").next().expect("code");
    code.lines().map(str::trim).filter(|line| line.starts_with("pub ") || line.starts_with("pub(")).map(|line| line.split(" {").next().expect("line").trim_end_matches(',')).collect()
}

#[test]
fn every_accessor_of_the_views_is_one_whose_reads_are_noted() {
    // The checkout of Windows may end the lines with a carriage return.
    let sources = [include_str!("../views.rs"), include_str!("related_files.rs"), include_str!("related_files/sealed.rs"), include_str!("../flow/related.rs")].map(|source| source.replace('\r', ""));
    assert_eq!(public(&sources[0]), VIEWS);
    assert_eq!(public(&sources[1]), RELATED_FILES);
    assert_eq!(public(&sources[2]), SEALED);
    assert_eq!(public(&sources[3]), RELATED_GRAPHS);
}

/// Names every field, so that a new one does not compile until it is looked at.
#[test]
fn every_field_of_the_views_is_one_that_holds_no_unrecorded_tree() {
    let UnitViews { scopes, flow, work, types } = UnitViews::default();
    let FlowView { graphs, related, files, taint } = FlowView::default();
    assert!(scopes.is_none() && flow.is_none() && types.is_none() && graphs.is_empty() && files.is_empty());
    assert_eq!((related.iter().count(), Arc::strong_count(&taint), *work.once(|| 1_u8)), (0, 1, 1));
}
