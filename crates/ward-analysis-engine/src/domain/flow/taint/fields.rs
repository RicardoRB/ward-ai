//! Fields of a class that one method stores a tainted value into are sources in its other methods.

use super::analysis::{self, Origins};
use super::entry::TaintEntry;
use super::local::LocalMethod;
use super::origins;
use super::spans::has_source;
use super::spec::TaintSpec;
use crate::domain::flow::ReachingDefinitions;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

const THIS: &str = "this";
const MAX_ROUNDS: usize = 4;

type Fields = BTreeMap<String, BTreeSet<String>>;

/// The fields that the methods of each class store tainted values into, by class.
pub(super) fn of(graphs: &[ControlFlowGraph], spec: &TaintSpec) -> Fields {
    let mut fields = Fields::new();
    for _ in 0..MAX_ROUNDS {
        let mut grown = false;
        for graph in graphs {
            grown |= add_stored(graph, spec, &mut fields);
        }
        if !grown {
            break;
        }
    }
    fields
}

fn add_stored(graph: &ControlFlowGraph, spec: &TaintSpec, fields: &mut Fields) -> bool {
    let Some(owner) = LocalMethod::owner_of(graph) else {
        return false;
    };
    let stored = stored_fields(graph, &spec_for(graph, spec, fields));
    let known = fields.entry(owner).or_default();
    let before = known.len();
    known.extend(stored);
    known.len() > before
}

fn stored_fields(graph: &ControlFlowGraph, spec: &TaintSpec) -> BTreeSet<String> {
    let mut fields = BTreeSet::new();
    if !has_source(graph, spec) {
        return fields;
    }
    let reaching = ReachingDefinitions::of(graph);
    let origins: Origins = origins::of(graph, &reaching, spec);
    for block in graph.blocks() {
        for site in block.sites.iter().filter(|site| {
            site.kind == FlowSiteKind::MemberWrite
                && site.qualifier == THIS
                && site.arguments.len() == 1
        }) {
            if analysis::taint_of(block, site.arguments[0], &reaching, &origins, spec).is_some() {
                fields.insert(site.name.clone());
            }
        }
    }
    fields
}

/// `spec` with the tainted fields of the class of `graph` as sources.
pub(super) fn spec_for(graph: &ControlFlowGraph, spec: &TaintSpec, fields: &Fields) -> TaintSpec {
    let tainted = LocalMethod::owner_of(graph).and_then(|owner| fields.get(&owner));
    let Some(tainted) = tainted.filter(|names| !names.is_empty()) else {
        return spec.clone();
    };
    let mut widened = spec.clone();
    widened
        .sources
        .extend(tainted.iter().map(|field| entry(field)));
    widened
}

fn entry(field: &str) -> TaintEntry {
    TaintEntry::new(
        FlowSiteKind::MemberRead,
        field,
        None,
        Some(THIS.to_owned()),
        Vec::new(),
    )
    .assuming(vec![format!("the field {field} is written by another method")])
}
