//! The getters of the types that a request handler binds from the request. A parameter source
//! entry whose qualifier is `getters` names an annotation (such as `@RequestBody`); every
//! parameter of the graphs of the file and of the files around it that carries that annotation and
//! has a resolved type makes the getters of that type sources. The value a getter returns is only
//! assumed to be what a request set, since the entity may have been stored and loaded again, so
//! the source carries an assumption and its findings are `possible`. Where the entity is the
//! handler parameter itself the flow is proven by the parameter source, which wins.

use super::entry::TaintEntry;
use super::spec::TaintSpec;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// The qualifier of a parameter source entry whose type's getters are sources too.
const QUALIFIER: &str = "getters";
const GETTERS: &str = "get*";

/// The annotated parameter types of the graphs, by annotation, sorted.
pub(super) fn types_of(
    graphs: &[ControlFlowGraph],
    related: &[ControlFlowGraph],
) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let sites = graphs
        .iter()
        .chain(related)
        .flat_map(|graph| graph.blocks().iter())
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Parameter);
    for site in sites {
        let Some(type_name) = &site.receiver_type else {
            continue;
        };
        for annotation in &site.annotations {
            found
                .entry(annotation.clone())
                .or_default()
                .insert(type_name.clone());
        }
    }
    found
}

/// `spec` with the getter sources of the types bound in `graphs` and `related`; a specification
/// with no binding entry reads none of them, so the graphs are not scanned for it.
pub(super) fn extended(spec: &TaintSpec, graphs: &[ControlFlowGraph], related: &[ControlFlowGraph]) -> TaintSpec {
    if !spec.sources.iter().any(is_binding) {
        return spec.clone();
    }
    extend(spec, &types_of(graphs, related))
}

/// The specification with the getter sources of the bound types added after its own sources.
pub(super) fn extend(spec: &TaintSpec, bound: &BTreeMap<String, BTreeSet<String>>) -> TaintSpec {
    let mut sources = spec.sources.clone();
    for entry in spec.sources.iter().filter(|entry| is_binding(entry)) {
        if let Some(types) = bound.get(&entry.name) {
            sources.extend(types.iter().map(|type_name| getters(type_name)));
        }
    }
    if sources.len() == spec.sources.len() {
        return spec.clone();
    }
    TaintSpec::new(sources, spec.sinks.clone(), spec.sanitizers.clone(), spec.propagators.clone())
}

fn is_binding(entry: &TaintEntry) -> bool {
    entry.kind == FlowSiteKind::Parameter && entry.qualifier.as_deref() == Some(QUALIFIER)
}

fn getters(type_name: &str) -> TaintEntry {
    TaintEntry::new(
        FlowSiteKind::Call,
        GETTERS,
        Some(type_name.to_owned()),
        None,
        Vec::new(),
    )
    .assuming(vec![format!(
        "a getter of {type_name} is assumed to return what a request set"
    )])
}
