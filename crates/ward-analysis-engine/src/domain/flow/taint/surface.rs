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
//!   sink, and for each rule the project's summary of it, or the digest of its whole graph, without
//!   places (see `graph_digest`), when the project does not know it (a file reads nothing else of a
//!   method whose summary the project gives).
//!
//! A check that a membership or a listing may vouch for has its proof read whole bodies of the
//! files around (`whole`): a file that has one, or that reads a file that has one, keys on their
//! text instead.

use super::graph_digest::{BytesDigest, GraphDigests};
use super::guarded_calls::checked_parameters;
use super::local::LocalMethod;
use super::member_lookups::reads_whole_bodies;
use super::shared::{SiteIndex, SiteNames};
use super::spans::{has_sink, has_source};
use super::spec::TaintSpec;
use super::summary::ProjectSummaries;
use super::typed_calls::typed_parameters;
use std::collections::{BTreeSet, HashSet};
use std::hash::{Hash, Hasher};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// The `name/arity` of every call of the graphs of a project: a method no call names is reached by
/// no file, so no file reads its body.
#[derive(Debug, Default, PartialEq)]
pub struct ProjectCalls(HashSet<String>);

impl ProjectCalls {
    /// The calls of `graphs`.
    pub fn of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>) -> Self {
        Self(graphs.flat_map(|graph| super::file::call_keys(std::slice::from_ref(graph))).collect())
    }
}

/// The graphs of one file as the files that depend on it read them.
pub struct FileSurface<'g> {
    graphs: &'g [ControlFlowGraph],
    index: SiteIndex,
    /// For each graph, its key `owner#name/arity` when a call of the project can reach it.
    reachable: Vec<Option<String>>,
    /// The digests of the graphs, each computed once for every rule that reads it.
    digests: GraphDigests<'g>,
}

impl<'g> FileSurface<'g> {
    /// The surface of `graphs` in a project whose calls are `calls`; `digest_of` digests the graphs
    /// that are read whole.
    #[must_use]
    pub fn of(graphs: &'g [ControlFlowGraph], calls: &ProjectCalls, digest_of: BytesDigest) -> Self {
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
        Self { graphs, index: SiteIndex::of(graphs.iter()), reachable, digests: GraphDigests::of(graphs, digest_of) }
    }

    /// Whether the files that read these graphs read whole bodies: a check that a membership or a
    /// listing may vouch for has the proof read every place that can write to the collection.
    #[must_use]
    pub fn whole(&self) -> bool {
        reads_whole_bodies(self.graphs)
    }

    /// The digest of every graph of the file, without places: what a file reads that reads whole
    /// bodies of this one.
    #[must_use]
    pub fn graphs_digest(&self) -> String {
        self.digests.all()
    }

    /// Writes the facets that no rule changes.
    pub fn write(&self, hasher: &mut dyn Hasher) {
        for (graph, reachable) in self.graphs.iter().zip(&self.reachable) {
            if let Some(signature) = LocalMethod::signature(graph) {
                (&signature.name, &signature.owner, signature.arity).hash(&mut Dyn(hasher));
            }
            super::dispatched::declared_marks(graph).hash(&mut Dyn(hasher));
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
        for (at, (graph, key)) in self.graphs.iter().zip(&self.reachable).enumerate() {
            let Some(key) = key else { continue };
            self.verify_admitted(graph, spec, any_source, any_sink);
            (any_source && has_source(graph, spec), any_sink && has_sink(graph, spec)).hash(&mut Dyn(hasher));
            match project.and_then(|project| project.summary_of(key, graph)) {
                Some(summary) => (true, summary).hash(&mut Dyn(hasher)),
                None => (false, self.digests.digest(at)).hash(&mut Dyn(hasher)),
            }
        }
    }

    /// Writes what the rule's analysis of this file reads from the project besides the files it
    /// depends on: for each of its methods the values that callers pass to it, and the tainted
    /// fields of other classes that it names. Whether it wrote anything.
    pub fn write_reads(&self, project: &ProjectSummaries, hasher: &mut dyn Hasher) -> bool {
        if !project.follows_flows() {
            return false;
        }
        let mut wrote = false;
        for (graph, key) in self.graphs.iter().zip(&self.reachable) {
            let Some(passed) = key.as_deref().and_then(|key| project.callers_of(key, graph)) else { continue };
            (key, passed).hash(&mut Dyn(hasher));
            wrote = true;
        }
        for (owner, names) in &project.fields {
            for name in names.iter().filter(|name| self.index.has_name(FlowSiteKind::MemberRead, name, None)) {
                (owner, name).hash(&mut Dyn(hasher));
                wrote = true;
            }
        }
        for name in project.readers().filter(|name| self.index.has_name(FlowSiteKind::Call, name, None)) {
            name.hash(&mut Dyn(hasher));
            wrote = true;
        }
        wrote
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

/// A `dyn Hasher` that `Hash` can write to.
struct Dyn<'h>(&'h mut dyn Hasher);

impl Hasher for Dyn<'_> {
    fn finish(&self) -> u64 {
        self.0.finish()
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::{Dyn, FileSurface, ProjectCalls};
    use std::hash::{DefaultHasher, Hasher};
    use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span};

    fn span() -> Span {
        Span::new(1, 1, 1, 2, 0, 1).expect("span")
    }

    fn site(kind: FlowSiteKind, name: &str, receiver: &str) -> FlowSite {
        let receiver_type = (!receiver.is_empty()).then(|| receiver.to_owned());
        FlowSite { kind, name: name.into(), qualifier: Default::default(), receiver_type: receiver_type.map(Into::into), annotations: Default::default(), arguments: Default::default(), span: span() }
    }

    /// A graph of body name `body` whose first block holds `sites`.
    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, span(), blocks, 0, 1).expect("graph")
    }

    fn digest_of(bytes: &[u8]) -> String {
        format!("{bytes:?}")
    }

    /// The digest of the facets of `graphs` that no rule changes, in a project whose graphs are
    /// `project`.
    fn written(graphs: &[ControlFlowGraph], project: &[ControlFlowGraph]) -> u64 {
        let mut hasher = DefaultHasher::new();
        FileSurface::of(graphs, &ProjectCalls::of(project.iter()), digest_of).write(&mut hasher);
        hasher.finish()
    }

    /// `lib#run(1)`, whose parameter is of type `parameter` and which calls `callee` on a receiver of
    /// type `receiver`.
    fn run(parameter: &str, callee: &str, receiver: &str) -> Vec<ControlFlowGraph> {
        vec![graph("lib#run(1)", vec![site(FlowSiteKind::Parameter, "value", parameter), site(FlowSiteKind::Call, callee, receiver)])]
    }

    #[test]
    fn the_type_of_a_parameter_is_read_and_the_calls_of_a_method_no_call_reaches_are_not() {
        let base = written(&run("String", "load", "Store"), &[]);
        assert_ne!(written(&run("Integer", "load", "Store"), &[]), base, "a parameter type");
        assert_eq!(written(&run("String", "load", "Cache"), &[]), base, "the receiver of a call in an unreached method");
        assert_eq!(written(&run("String", "save", "Store"), &[]), base, "a call in an unreached method");
    }

    #[test]
    fn the_calls_of_a_method_a_call_of_the_project_reaches_are_read() {
        let caller = [graph("app#main(0)", vec![FlowSite { arguments: vec![span()].into(), ..site(FlowSiteKind::Call, "run", "") }])];
        assert_ne!(written(&run("String", "save", "Store"), &caller), written(&run("String", "load", "Store"), &caller));
    }

    /// The place a frontend writes into the name of a function without one moves with the code
    /// above it. Such a name is no signature, so nothing reads it here.
    #[test]
    fn a_place_in_a_name_is_not_read() {
        let caller = [graph("app#main(0)", vec![FlowSite { arguments: vec![span()].into(), ..site(FlowSiteKind::Call, "run", "") }])];
        for (name, moved) in [("<anonymous>@3:7", "<anonymous>@4:9"), ("<lambda>@3:7", "<lambda>@4:9"), ("Shell#closure@120(0)", "Shell#closure@129(0)")] {
            let of = |body: &str| written(&[graph(body, Vec::new())], &caller);
            assert_eq!(of(name), of(moved), "{name}");
        }
    }

    #[test]
    fn a_check_that_a_membership_may_vouch_for_has_the_readers_read_whole_bodies() {
        let calls = ProjectCalls::default();
        assert!(FileSurface::of(&[graph("lib#run(0)", vec![site(FlowSiteKind::Call, "<null-checked>", "")])], &calls, digest_of).whole());
        assert!(!FileSurface::of(&run("String", "load", "Store"), &calls, digest_of).whole());
    }

    #[test]
    fn what_a_mark_declares_is_read() {
        let mark = |value: &str| vec![graph(&format!("Web#ward:member:store:{value}"), Vec::new())];
        assert_ne!(written(&mark("Store"), &[]), written(&mark("Cache"), &[]));
    }

    #[test]
    fn a_method_that_a_call_reaches_as_an_extension_is_read() {
        let extended = FlowSite { annotations: vec!["ward:receiver:1,1,1,2,0,1".to_owned()].into(), ..site(FlowSiteKind::Call, "run", "") };
        let caller = [graph("app#main(0)", vec![extended])];
        assert_ne!(written(&run("String", "save", "Store"), &caller), written(&run("String", "load", "Store"), &caller));
    }

    #[test]
    fn the_writer_finishes_with_the_hash_of_what_was_written() {
        let mut expected = DefaultHasher::new();
        expected.write(b"abc");
        let mut inner = DefaultHasher::new();
        let mut writer = Dyn(&mut inner);
        writer.write(b"abc");
        assert_eq!(writer.finish(), expected.finish());
    }
}
