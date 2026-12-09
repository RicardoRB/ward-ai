//! What the taint rules of one file compute from its graphs alone, so the first rule that needs it
//! builds it and the other rules of the file read it instead of building it again.

use super::dispatched::{self, Known};
use super::file::{call_keys, reachable};
use super::local::LocalMethod;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// The parts of the preparation of a file that no specification changes. A value belongs to one
/// file: it is filled from the graphs and the related graphs of the first call and is read, for
/// the same file, by every later call.
#[derive(Debug, Default)]
pub struct FileShared {
    known: OnceLock<Known>,
    reach: OnceLock<BTreeMap<String, LocalMethod>>,
    sites: OnceLock<SiteIndex>,
    builds: std::sync::atomic::AtomicUsize,
}

impl FileShared {
    /// The methods and subtypes that the graphs and the related graphs declare.
    pub(super) fn known(&self, graphs: &[ControlFlowGraph], related: &[ControlFlowGraph]) -> &Known {
        self.known.get_or_init(|| {
            self.builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            dispatched::known(graphs, related)
        })
    }

    /// The methods of the related files that the graphs call, directly or through each other. The
    /// calls are read before a receiver is renamed, which changes no name or arity.
    pub(super) fn reach(
        &self,
        graphs: &[ControlFlowGraph],
        related: &[ControlFlowGraph],
    ) -> &BTreeMap<String, LocalMethod> {
        self.reach.get_or_init(|| {
            self.builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            reachable(related, &call_keys(graphs), graphs)
        })
    }

    /// The names of the sites of the graphs and the related graphs.
    pub(super) fn sites(&self, graphs: &[ControlFlowGraph], related: &[ControlFlowGraph]) -> &SiteIndex {
        self.sites.get_or_init(|| {
            self.builds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            SiteIndex::of(graphs, related)
        })
    }

    /// How many times a shared part was built, at most two however many rules ran.
    #[must_use]
    pub fn builds(&self) -> usize {
        self.builds.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The names of the sites of a file and of the files around it, by kind, and the annotations of
/// its parameters.
#[derive(Debug, Default)]
pub(super) struct SiteIndex {
    names: BTreeMap<FlowSiteKind, BTreeSet<String>>,
    annotations: BTreeSet<String>,
}

impl SiteIndex {
    fn of(graphs: &[ControlFlowGraph], related: &[ControlFlowGraph]) -> Self {
        let mut index = Self::default();
        let sites = graphs
            .iter()
            .chain(related)
            .flat_map(|graph| graph.blocks().iter())
            .flat_map(|block| block.sites.iter());
        for site in sites {
            let names = index.names.entry(site.kind).or_default();
            if !names.contains(&site.name) {
                names.insert(site.name.clone());
            }
            if site.kind == FlowSiteKind::Parameter {
                index.annotations.extend(site.annotations.iter().cloned());
            }
        }
        index
    }

    /// Whether a parameter carries the annotation.
    pub(super) fn has_annotation(&self, annotation: &str) -> bool {
        self.annotations.contains(annotation)
    }

    /// Whether a site of `kind` is named `name`, or, for a name that ends in `*`, starts with
    /// `prefix` and goes on.
    pub(super) fn has_name(&self, kind: FlowSiteKind, name: &str, prefix: Option<&str>) -> bool {
        let Some(names) = self.names.get(&kind) else {
            return false;
        };
        match prefix {
            None => names.contains(name),
            Some(prefix) => names
                .range(prefix.to_owned()..)
                .take_while(|found| found.starts_with(prefix))
                .any(|found| found.len() > prefix.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::entry::TaintEntry;
    use super::super::file::run_shared;
    use super::super::spec::TaintSpec;
    use super::*;
    use ward_analysis_api::domain::ir::{BasicBlock, FlowSite, Span};

    fn call(name: &str) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: name.to_owned(),
            qualifier: String::new(),
            receiver_type: None,
            annotations: Vec::new(),
            arguments: vec![Span::NOWHERE],
            span: Span::NOWHERE,
        }
    }

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
    }

    fn spec(source: &str, sink: &str) -> TaintSpec {
        TaintSpec::new(
            vec![TaintEntry::new(FlowSiteKind::Call, source, None, None, Vec::new())],
            vec![TaintEntry::new(FlowSiteKind::Call, sink, None, None, vec![0])],
            Vec::new(),
            Vec::new(),
        )
    }

    #[test]
    fn the_rules_of_one_file_build_what_they_share_once() {
        let own = [graph("Caller#run(0)", vec![call("read"), call("exec"), call("query")])];
        let related = [graph("Helper#clean(1)", vec![call("trim")])];
        let shared = FileShared::default();
        for rule in 0..40 {
            let sink = if rule % 2 == 0 { "exec" } else { "query" };
            let _ = run_shared(&own, &related, &shared, None, &spec("read", sink));
        }
        assert_eq!(shared.builds(), 3, "the sites, the known methods and the reached methods");
    }

    #[test]
    fn a_rule_whose_sink_is_named_nowhere_prepares_nothing() {
        let own = [graph("Caller#run(0)", vec![call("read"), call("exec")])];
        let shared = FileShared::default();
        assert!(run_shared(&own, &[], &shared, None, &spec("read", "launch")).is_empty());
        assert_eq!(shared.builds(), 1, "only the index of names");
    }

    #[test]
    fn a_rule_whose_source_is_named_nowhere_prepares_nothing() {
        let own = [graph("Caller#run(0)", vec![call("read"), call("exec")])];
        let related = [graph("Helper#fetch(0)", vec![call("load")])];
        let shared = FileShared::default();
        assert!(run_shared(&own, &related, &shared, None, &spec("receive", "exec")).is_empty());
        assert_eq!(shared.builds(), 1, "only the index of names");
        assert_eq!(run_shared(&own, &related, &shared, None, &spec("load", "exec")).len(), 0, "a source in a related file passes the gate");
        assert_eq!(shared.builds(), 3);
    }
}
