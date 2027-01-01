//! Fields of a class that one method stores a tainted value into are sources in its other methods.

use super::analysis::{self, Origins};
use super::entry::TaintEntry;
use super::local::LocalMethod;
use super::origins;
use super::spans::has_source;
use super::spec::TaintSpec;
use crate::domain::flow::ReachingDefinitions;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSite, FlowSiteKind};

const THIS: &str = "this";
const MAX_ROUNDS: usize = 4;

/// The fields that the methods of each class store tainted values into, by class.
pub(super) type Fields = BTreeMap<String, BTreeSet<String>>;

/// The fields that the methods of each class store tainted values into, by class, starting from
/// the fields `known` already.
///
/// With `statics`, a write `Class.f = value` stores into a field of that class as well (see
/// `Owners`).
///
/// A method stores what its class's tainted fields and the specification make of it, so it is read
/// again only when the fields of its class grew; a method with no write of a field, or with no
/// source and no read of a tainted field, stores nothing.
pub(super) fn seeded(graphs: &[ControlFlowGraph], spec: &TaintSpec, known: Fields, statics: bool) -> Fields {
    Writers::of(graphs, statics).seeded(|at| Cow::Borrowed(&graphs[at]), |_| true, spec, known)
}

/// What `seeded` reads of graphs that no specification changes: the graphs that write a field of
/// their class, by place, and the classes (see `Owners`). A mark adds and removes no field write.
#[derive(Debug)]
pub(super) struct Writers {
    owners: Owners,
    writing: Vec<(usize, String)>,
}

impl Writers {
    /// The places of the graphs that write a field.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn places(&self) -> impl Iterator<Item = usize> {
        self.writing.iter().map(|(at, _)| *at)
    }

    pub(super) fn of(graphs: &[ControlFlowGraph], statics: bool) -> Self {
        let writing = graphs
            .iter()
            .enumerate()
            .filter(|(_, graph)| writes_field(graph, statics))
            .filter_map(|(at, graph)| LocalMethod::owner_of(graph).map(|owner| (at, owner)))
            .collect();
        Self { owners: Owners::of(graphs, statics), writing }
    }

    /// `seeded` over the graphs that these are the writers of, read through `graph_at`. A graph
    /// that `may_have_source` rejects has no source of `spec`, so it is read only for the tainted
    /// fields of its class.
    pub(super) fn seeded<'g>(&self, graph_at: impl Fn(usize) -> Cow<'g, ControlFlowGraph>, may_have_source: impl Fn(usize) -> bool, spec: &TaintSpec, known: Fields) -> Fields {
        let mut fields = known;
        let sourced: Vec<bool> = self.writing.iter().map(|(at, _)| may_have_source(*at) && has_source(&graph_at(*at), spec)).collect();
        let mut read_at: Vec<Option<usize>> = vec![None; self.writing.len()];
        for _ in 0..MAX_ROUNDS {
            let mut grown = false;
            for (writer, (at, owner)) in self.writing.iter().enumerate() {
                let tainted = fields.get(owner).map_or(0, BTreeSet::len);
                if read_at[writer] == Some(tainted) {
                    continue;
                }
                read_at[writer] = Some(tainted);
                // without a source and with no tainted field to read, nothing can be stored
                if !sourced[writer] && tainted == 0 {
                    continue;
                }
                let graph = graph_at(*at);
                if sourced[writer] || reads_tainted(&graph, &fields) {
                    grown |= add_stored(&graph, owner, spec, &mut fields, &self.owners);
                }
            }
            if !grown {
                break;
            }
        }
        fields
    }
}

/// The classes of the graphs by simple name: a write `Holder.f = value` stores into the field of
/// the one class named `Holder` there is, or a class that no graph has (one with fields only), by
/// its name. Without `statics` no write is read that way.
#[derive(Debug)]
struct Owners {
    by_name: BTreeMap<String, BTreeSet<String>>,
    statics: bool,
}

impl Owners {
    fn of(graphs: &[ControlFlowGraph], statics: bool) -> Self {
        let mut by_name: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        if statics {
            for owner in graphs.iter().filter_map(LocalMethod::owner_of) {
                by_name.entry(simple(&owner).to_owned()).or_default().insert(owner);
            }
        }
        Self { by_name, statics }
    }

    /// The class that `name` names, when it is the only one.
    fn named(&self, name: &str) -> Option<&String> {
        let owners = self.by_name.get(name)?;
        let mut all = owners.iter();
        all.next().filter(|_| all.next().is_none())
    }
}

fn simple(owner: &str) -> &str {
    owner.rsplit('.').next().unwrap_or(owner)
}

fn add_stored(graph: &ControlFlowGraph, owner: &str, spec: &TaintSpec, fields: &mut Fields, owners: &Owners) -> bool {
    let stored = stored_fields(graph, &spec_for(graph, spec, fields), simple(owner), owners.statics);
    let mut grown = add(fields, owner, stored.own);
    for (class, names) in stored.classes {
        // a class with no method (a holder of constants) has no graph, so it is known by its name
        let written = owners.named(&class).cloned().unwrap_or(class);
        grown |= add(fields, &written, names);
    }
    grown
}

fn add(fields: &mut Fields, owner: &str, names: BTreeSet<String>) -> bool {
    if names.is_empty() {
        return false;
    }
    let known = fields.entry(owner.to_owned()).or_default();
    let before = known.len();
    known.extend(names);
    known.len() > before
}

/// The fields that one method stores tainted values into.
struct Stored {
    /// Fields of its own class, written as `f`, `this.f` or `Class.f`.
    own: BTreeSet<String>,
    /// Fields of another class that it names, written as `Class.f`, by class name.
    classes: BTreeMap<String, BTreeSet<String>>,
}

/// Whether `site` writes a field that a method of the class may store a value into.
fn is_field_write(site: &FlowSite, statics: bool) -> bool {
    site.kind == FlowSiteKind::MemberWrite && site.arguments.len() == 1 && (site.qualifier == THIS || (statics && is_class_name(&site.qualifier)))
}

/// Whether `graph` writes a field (see `is_field_write`).
fn writes_field(graph: &ControlFlowGraph, statics: bool) -> bool {
    graph.blocks().iter().flat_map(|block| block.sites.iter()).any(|site| is_field_write(site, statics))
}

/// The fields that `graph` stores tainted values into; `spec` has a source in it and `graph`
/// writes a field.
fn stored_fields(graph: &ControlFlowGraph, spec: &TaintSpec, own_class: &str, statics: bool) -> Stored {
    let mut stored = Stored { own: BTreeSet::new(), classes: BTreeMap::new() };
    let reaching = ReachingDefinitions::of(graph);
    let origins: Origins = origins::of(graph, &reaching, spec);
    for block in graph.blocks() {
        for site in block.sites.iter().filter(|site| is_field_write(site, statics)) {
            if analysis::taint_of(block, site.arguments[0], &reaching, &origins, spec).is_none() {
                continue;
            }
            if site.qualifier == THIS || site.qualifier == own_class {
                stored.own.insert(site.name.to_string());
            } else {
                stored.classes.entry(site.qualifier.to_string()).or_default().insert(site.name.to_string());
            }
        }
    }
    stored
}

/// The simple name of a class, which by convention starts with a capital.
fn is_class_name(qualifier: &str) -> bool {
    let mut chars = qualifier.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase()) && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// `spec` with the tainted fields of the class of `graph` as sources.
pub(super) fn spec_for<'s>(graph: &ControlFlowGraph, spec: &'s TaintSpec, fields: &Fields) -> Cow<'s, TaintSpec> {
    let tainted = LocalMethod::owner_of(graph).and_then(|owner| fields.get(&owner));
    let Some(tainted) = tainted.filter(|names| !names.is_empty()) else {
        return Cow::Borrowed(spec);
    };
    Cow::Owned(spec.with_sources_after(tainted.iter().map(|field| entry(field))))
}

/// `spec` with every tainted field as a source wherever `this` reads it: every entry that
/// `spec_for` adds for some graph is among its sources.
pub(super) fn of_every_class(spec: &TaintSpec, fields: &Fields) -> TaintSpec {
    spec.with_sources_after(fields.values().flatten().map(|field| entry(field)))
}

/// Whether `graph` reads a field that is tainted in its class.
pub(super) fn reads_tainted(graph: &ControlFlowGraph, fields: &Fields) -> bool {
    let tainted = LocalMethod::owner_of(graph).and_then(|owner| fields.get(&owner));
    tainted.is_some_and(|names| reads(graph, names))
}

/// Like `reads_tainted` for a method, whose class is known without reading its body name.
pub(super) fn method_reads_tainted(method: &LocalMethod, fields: &Fields) -> bool {
    fields.get(&method.owner).is_some_and(|names| reads(&method.graph, names))
}

fn reads(graph: &ControlFlowGraph, names: &BTreeSet<String>) -> bool {
    !names.is_empty()
        && graph
            .blocks()
            .iter()
            .flat_map(|block| block.sites.iter())
            .any(|site| site.kind == FlowSiteKind::MemberRead && site.qualifier == THIS && names.contains(site.name.as_str()))
}

/// `spec` with the tainted fields of every class as sources where another class reads them as
/// `Class.f`, which is how a static field is read from outside its class.
pub(super) fn with_statics(spec: &TaintSpec, fields: &Fields) -> TaintSpec {
    let statics = fields.iter().flat_map(|(owner, names)| {
        names.iter().flat_map(move |name| {
            [simple(owner), owner.as_str()].into_iter().map(move |class| {
                TaintEntry::new(FlowSiteKind::MemberRead, name.clone(), None, Some(format!("={class}")), Vec::new())
                    .assuming(vec![format!("the field {name} of {owner} is written by another method")])
            })
        })
    });
    spec.with_sources_after(statics)
}

fn entry(field: &str) -> TaintEntry {
    TaintEntry::new(
        FlowSiteKind::MemberRead,
        field,
        None,
        Some(format!("={THIS}")),
        Vec::new(),
    )
    .assuming(vec![format!("the field {field} is written by another method")])
}
