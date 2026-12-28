//! The getters of the types that a request handler binds from the request. A parameter source
//! entry whose qualifier is `getters` names an annotation (such as `@RequestBody`); every
//! parameter of the graphs of the file and of the files around it that carries that annotation and
//! has a resolved type makes the getters of that type sources. The value a getter returns is only
//! assumed to be what a request set, since the entity may have been stored and loaded again, so
//! the source carries an assumption and its findings are `possible`. Where the entity is the
//! handler parameter itself the flow is proven by the parameter source, which wins.

use super::entry::TaintEntry;
use super::shared::SiteNames;
use super::spec::TaintSpec;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

/// The qualifier of a parameter source entry whose type's getters are sources too.
const QUALIFIER: &str = "getters";
const GETTERS: &str = "get*";

/// The annotated parameter types of the graphs, by annotation, sorted.
pub(super) fn types_of<'g>(graphs: impl Iterator<Item = &'g ControlFlowGraph>) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let sites = graphs
        .flat_map(|graph| graph.blocks().iter())
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Parameter);
    for site in sites {
        let Some(type_name) = &site.receiver_type else {
            continue;
        };
        for annotation in &site.annotations {
            found
                .entry(annotation.to_string())
                .or_default()
                .insert(type_name.to_string());
        }
    }
    found
}

/// `spec` with the getter sources of the types that `bound` gives; a specification with no binding
/// entry reads none of them, so `bound` is not asked for them.
pub(super) fn extended<'b>(spec: &TaintSpec, bound: impl FnOnce() -> &'b BTreeMap<String, BTreeSet<String>>) -> TaintSpec {
    if !spec.sources.iter().any(is_binding) {
        return spec.clone();
    }
    extend(spec, bound())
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

/// Whether a call of `sites` may be a getter that `extended` adds as a source, judged by name.
pub(super) fn may_read(spec: &TaintSpec, sites: &dyn SiteNames) -> bool {
    spec.sources.iter().any(is_binding) && getters("").may_occur_in(sites)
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
