//! What the taint analysis of a file reads from another file, for the key of the outcome cached for
//! every file that depends on it (#1201). A file that depends on another reads its graphs only
//! through these facets, so an edit that changes none of them, such as most edits of a method
//! body whose summaries stay the same, leaves the key of every file that depends on it as it was:
//!
//! - what the body name of each graph names: the method's name, owner and arity, and the subtype
//!   it declares. A reader reads nothing else of a body name, such as the place a lambda or a type
//!   declaration starts;
//! - the parameter sites of each graph (the bound types);
//! - for each rule, which of its sources and sinks the names of the file's sites admit;
//! - for each method a call of the project can reach: the calls it makes, the parameters it checks
//!   against an allow-list or sets a content type on, for each rule whether it has a source or a
//!   sink, and for each rule the project's summary of it, or its whole graph when the project does
//!   not know it (a file reads nothing else of a method whose summary the project gives).
//!
//! A check that a membership or a listing may vouch for has its proof read whole bodies of the
//! files around (`whole`): a file that has one, or that reads a file that has one, keys on their
//! text instead.

use super::guarded_calls::checked_parameters;
use super::local::LocalMethod;
use super::member_lookups::reads_whole_bodies;
use super::shared::SiteIndex;
use super::spans::{has_sink, has_source};
use super::spec::TaintSpec;
use super::summary::ProjectSummaries;
use super::typed_calls::typed_parameters;
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// The `name/arity` of every call of the graphs of a project: a method no call names is reached by
/// no file, so no file reads its body.
#[derive(Debug, Default)]
pub struct ProjectCalls(HashSet<String>);

impl ProjectCalls {
    /// The calls of `graphs`.
    pub fn of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>) -> Self {
        Self(
            graphs
                .flat_map(|graph| graph.blocks().iter())
                .flat_map(|block| block.sites.iter())
                .filter(|site| site.kind == FlowSiteKind::Call)
                .map(|site| LocalMethod::key_of(&site.name, site.arguments.len()))
                .collect(),
        )
    }
}

/// The graphs of one file as the files that depend on it read them.
pub struct FileSurface<'g> {
    graphs: &'g [ControlFlowGraph],
    index: SiteIndex,
    /// For each graph, its key `owner#name/arity` when a call of the project can reach it.
    reachable: Vec<Option<String>>,
}

impl<'g> FileSurface<'g> {
    /// The surface of `graphs` in a project whose calls are `calls`.
    #[must_use]
    pub fn of(graphs: &'g [ControlFlowGraph], calls: &ProjectCalls) -> Self {
        let keys: Vec<Option<String>> = graphs
            .iter()
            .map(|graph| {
                LocalMethod::signature(graph)
                    .filter(|signature| !signature.owner.is_empty() && calls.0.contains(&signature.name_key()))
                    .map(|signature| format!("{}#{}", signature.owner, signature.name_key()))
            })
            .collect();
        // A key that two graphs of the file declare is ambiguous in every closure that holds the
        // file, so no reader reaches either graph.
        let reachable = keys.iter().map(|key| key.clone().filter(|key| keys.iter().flatten().filter(|other| *other == key).count() == 1)).collect();
        Self { graphs, index: SiteIndex::of(graphs.iter()), reachable }
    }

    /// Whether the files that read these graphs read whole bodies: a check that a membership or a
    /// listing may vouch for has the proof read every place that can write to the collection.
    #[must_use]
    pub fn whole(&self) -> bool {
        reads_whole_bodies(self.graphs)
    }

    /// Writes the facets that no rule changes.
    pub fn write(&self, hasher: &mut dyn Hasher) {
        for (graph, reachable) in self.graphs.iter().zip(&self.reachable) {
            if let Some(signature) = LocalMethod::signature(graph) {
                (&signature.name, &signature.owner, signature.arity).hash(&mut Dyn(hasher));
            }
            if let Some(subtype) = super::dispatched::subtype_of(graph) {
                subtype.hash(&mut Dyn(hasher));
            }
            for site in graph.blocks().iter().flat_map(|block| block.sites.iter()).filter(|site| site.kind == FlowSiteKind::Parameter) {
                (&site.receiver_type, &site.annotations).hash(&mut Dyn(hasher));
            }
            if reachable.is_none() {
                continue;
            }
            let calls: BTreeSet<String> = super::file::call_keys(std::slice::from_ref(graph));
            calls.hash(&mut Dyn(hasher));
            let method = LocalMethod::parse(graph).map(|method| method.into_external(false));
            if let Some(method) = method {
                (typed_parameters(&method), checked_parameters(&method)).hash(&mut Dyn(hasher));
            }
        }
    }

    /// Writes the facets that the rule of `spec` reads, with the project's summaries `project`.
    pub fn write_rule(&self, spec: &TaintSpec, project: Option<&ProjectSummaries>, hasher: &mut dyn Hasher) {
        let sources: Vec<bool> = spec.sources.iter().map(|entry| entry.may_occur_in(&self.index)).collect();
        let sinks: Vec<bool> = spec.sinks.iter().map(|entry| entry.may_occur_in(&self.index)).collect();
        (&sources, &sinks).hash(&mut Dyn(hasher));
        let (any_source, any_sink) = (sources.contains(&true), sinks.contains(&true));
        for (graph, key) in self.graphs.iter().zip(&self.reachable) {
            let Some(key) = key else { continue };
            self.verify_admitted(graph, spec, any_source, any_sink);
            (any_source && has_source(graph, spec), any_sink && has_sink(graph, spec)).hash(&mut Dyn(hasher));
            match project.and_then(|project| project.summary_of(key, graph)) {
                Some(summary) => (true, summary).hash(&mut Dyn(hasher)),
                None => {
                    false.hash(&mut Dyn(hasher));
                    let mut whole = Dyn(hasher);
                    let _ = write!(whole, "{graph:?}");
                }
            }
        }
    }

    /// Verify mode: a file whose site names admit no source (or sink) of a rule has none.
    #[cfg(any(test, feature = "verify-shared"))]
    fn verify_admitted(&self, graph: &ControlFlowGraph, spec: &TaintSpec, any_source: bool, any_sink: bool) {
        assert!(any_source || !has_source(graph, spec), "read surface: a source that the site names of {} do not admit", graph.body());
        assert!(any_sink || !has_sink(graph, spec), "read surface: a sink that the site names of {} do not admit", graph.body());
    }

    #[cfg(not(any(test, feature = "verify-shared")))]
    fn verify_admitted(&self, _: &ControlFlowGraph, _: &TaintSpec, _: bool, _: bool) {}
}

/// A `dyn Hasher` that `Hash` and `fmt::Write` can write to.
struct Dyn<'h>(&'h mut dyn Hasher);

impl Hasher for Dyn<'_> {
    fn finish(&self) -> u64 {
        self.0.finish()
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }
}

impl std::fmt::Write for Dyn<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.write(text.as_bytes());
        Ok(())
    }
}
