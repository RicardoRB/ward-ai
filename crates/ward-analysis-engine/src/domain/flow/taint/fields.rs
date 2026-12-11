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
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSiteKind};

const THIS: &str = "this";
const MAX_ROUNDS: usize = 4;

/// The fields that the methods of each class store tainted values into, by class.
pub(super) type Fields = BTreeMap<String, BTreeSet<String>>;

/// The fields that the methods of each class store tainted values into, by class, starting from
/// the fields `known` already. With `statics`, a write `Class.f = value`
/// stores into a field of that class as well (see `Owners`).
pub(super) fn seeded(graphs: &[ControlFlowGraph], spec: &TaintSpec, known: Fields, statics: bool) -> Fields {
    let owners = Owners::of(graphs, statics);
    let mut fields = known;
    for _ in 0..MAX_ROUNDS {
        let mut grown = false;
        for graph in graphs {
            grown |= add_stored(graph, spec, &mut fields, &owners);
        }
        if !grown {
            break;
        }
    }
    fields
}

/// The classes of the graphs by simple name: a write `Holder.f = value` stores into the field of
/// the one class named `Holder` there is, or a class that no graph has (one with fields only), by
/// its name. Without `statics` no write is read that way.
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

fn add_stored(graph: &ControlFlowGraph, spec: &TaintSpec, fields: &mut Fields, owners: &Owners) -> bool {
    let Some(owner) = LocalMethod::owner_of(graph) else {
        return false;
    };
    let stored = stored_fields(graph, &spec_for(graph, spec, fields), simple(&owner), owners.statics);
    let mut grown = add(fields, &owner, stored.own);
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

fn stored_fields(graph: &ControlFlowGraph, spec: &TaintSpec, own_class: &str, statics: bool) -> Stored {
    let mut stored = Stored { own: BTreeSet::new(), classes: BTreeMap::new() };
    if !has_source(graph, spec) {
        return stored;
    }
    let reaching = ReachingDefinitions::of(graph);
    let origins: Origins = origins::of(graph, &reaching, spec);
    for block in graph.blocks() {
        for site in block.sites.iter().filter(|site| {
            site.kind == FlowSiteKind::MemberWrite
                && site.arguments.len() == 1
                && (site.qualifier == THIS || (statics && is_class_name(&site.qualifier)))
        }) {
            if analysis::taint_of(block, site.arguments[0], &reaching, &origins, spec).is_none() {
                continue;
            }
            if site.qualifier == THIS || site.qualifier == own_class {
                stored.own.insert(site.name.clone());
            } else {
                stored.classes.entry(site.qualifier.clone()).or_default().insert(site.name.clone());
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

/// Whether `graph` reads a field that is tainted in its class.
pub(super) fn reads_tainted(graph: &ControlFlowGraph, fields: &Fields) -> bool {
    let tainted = LocalMethod::owner_of(graph).and_then(|owner| fields.get(&owner));
    tainted.is_some_and(|names| {
        graph
            .blocks()
            .iter()
            .flat_map(|block| block.sites.iter())
            .any(|site| site.kind == FlowSiteKind::MemberRead && site.qualifier == THIS && names.contains(&site.name))
    })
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
