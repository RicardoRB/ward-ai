//! Finds the class of a call by the member rules that a frontend asks for with the `ward:lookup`
//! annotation: inherited and `base.` members, `using static` types, type aliases, fields of
//! another part or of a base type, receivers that a factory returns, and extension methods. The
//! graphs of the project say what each type declares with marks (`dispatched::declared_marks`).
//! A target that is not known, or that two types could be, is no target.

use super::dispatched::Known;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{FlowSite, Span};

const LOOKUP: &str = "ward:lookup";
const INHERITED: &str = "ward:inherited";
const BASE: &str = "ward:base";
const STATIC: &str = "ward:static:";
const FIELD: &str = "ward:field:";
const RETURNED: &str = "ward:returned:";
const WRITTEN: &str = "ward:written:";
pub(super) const RECEIVER: &str = "ward:receiver:";

/// The method a call reaches.
pub(super) enum Target {
    /// A method of this class, with the arguments as written.
    Class(String),
    /// An extension method of this class, whose first argument is the receiver at the span.
    Extension(String, Span),
}

/// Whether the frontend asks for the member rules for `site`.
pub(super) fn asked(site: &FlowSite) -> bool {
    annotated(site, LOOKUP).is_some()
}

fn annotated<'s>(site: &'s FlowSite, prefix: &'s str) -> Option<&'s str> {
    site.annotations.iter().find_map(|note| note.strip_prefix(prefix))
}

/// The method that `site`, in a method of `caller`, reaches.
pub(super) fn target(site: &FlowSite, caller: &str, known: &Known) -> Option<Target> {
    let key = format!("{}/{}", site.name, site.arguments.len());
    let base = annotated(site, BASE).is_some();
    if base || annotated(site, INHERITED).is_some() {
        let start = if base { bases(known, caller) } else { vec![caller.to_owned()] };
        return declaring(known, start, &key).or_else(|| imported(site, known, &key)).map(Target::Class);
    }
    let declared = receiver_type(site, caller, known);
    declared
        .as_ref()
        .and_then(|kind| declaring(known, vec![kind.clone()], &key).or_else(|| only_implementor(known, kind, &key)))
        .map(Target::Class)
        .or_else(|| extension(site, declared.as_deref(), known))
}

/// The type of the receiver: of the call that returned it, of the member it names, or as written.
fn receiver_type(site: &FlowSite, caller: &str, known: &Known) -> Option<String> {
    let returned = annotated(site, RETURNED).and_then(|made| {
        let (kind, method) = made.split_once('#')?;
        let start = if kind.is_empty() { caller.to_owned() } else { aliased(known, kind.to_owned()) };
        first(known, vec![start], |owner| {
            let found = known.subtypes_of(&format!("{owner}#ward:returns:{method}"));
            if found.is_empty() && known.declares(&format!("{owner}#{method}")) { vec![String::new()] } else { found }
        })
    });
    let member = || annotated(site, FIELD).and_then(|name| first(known, vec![caller.to_owned()], |owner| known.subtypes_of(&format!("{owner}#ward:member:{name}"))));
    returned.or_else(member).or_else(|| site.receiver_type.as_deref().map(str::to_owned)).map(|kind| aliased(known, kind))
}

fn aliased(known: &Known, kind: String) -> String {
    only(known.subtypes_of(&format!("{kind}#ward:alias")).into_iter().collect()).unwrap_or(kind)
}

fn only(found: BTreeSet<String>) -> Option<String> {
    let mut found = found.into_iter();
    found.next().filter(|_| found.next().is_none())
}

fn bases(known: &Known, kind: &str) -> Vec<String> {
    known.subtypes_of(&format!("{kind}#ward:base"))
}

/// What `found` gives at the nearest level of `start` and its bases that gives anything, when it
/// is one thing.
fn first(known: &Known, start: Vec<String>, found: impl Fn(&str) -> Vec<String>) -> Option<String> {
    let mut seen: BTreeSet<String> = start.iter().cloned().collect();
    let mut level = start;
    while !level.is_empty() {
        let hits: BTreeSet<String> = level.iter().flat_map(|kind| found(kind)).collect();
        if !hits.is_empty() {
            return only(hits);
        }
        level = level.iter().flat_map(|kind| bases(known, kind)).filter(|base| seen.insert(base.clone())).collect();
    }
    None
}

fn declaring(known: &Known, start: Vec<String>, key: &str) -> Option<String> {
    first(known, start, |owner| if known.declares(&format!("{owner}#{key}")) { vec![owner.to_owned()] } else { Vec::new() })
}

/// The one `using static` type, of the file or of the project, that declares a bare call.
fn imported(site: &FlowSite, known: &Known, key: &str) -> Option<String> {
    if !site.qualifier.is_empty() {
        return None;
    }
    let written = site.annotations.iter().filter_map(|note| note.strip_prefix(STATIC)).map(str::to_owned);
    let types: BTreeSet<String> = written.chain(known.subtypes_of("#ward:static")).filter(|kind| known.declares(&format!("{kind}#{key}"))).collect();
    only(types)
}

/// The one class of the subtypes of `declared` that declares the method.
pub(super) fn only_implementor(known: &Known, declared: &str, key: &str) -> Option<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![declared.to_owned()];
    while let Some(next) = pending.pop() {
        for sub in known.subtypes_of(&next) {
            if found.insert(sub.clone()) {
                pending.push(sub);
            }
        }
    }
    only(found.into_iter().filter(|owner| known.declares(&format!("{owner}#{key}"))).collect())
}

/// The one extension method of the call's name whose first parameter takes the receiver's type.
fn extension(site: &FlowSite, declared: Option<&str>, known: &Known) -> Option<Target> {
    let at = span(annotated(site, RECEIVER)?)?;
    let kind = declared.or_else(|| annotated(site, WRITTEN))?;
    let mut takes = vec![kind.to_owned()];
    let mut next = 0;
    while next < takes.len() {
        let more: Vec<String> = bases(known, &takes[next]).into_iter().filter(|base| !takes.contains(base)).collect();
        takes.extend(more);
        next += 1;
    }
    let key = format!("{}/{}", site.name, site.arguments.len() + 1);
    let owners = known.subtypes_of(&format!("#ward:extension:{key}")).into_iter().filter_map(|found| {
        let (owner, first) = found.split_once('|')?;
        (takes.iter().any(|taken| taken == first) && known.declares(&format!("{owner}#{key}"))).then(|| owner.to_owned())
    });
    only(owners.collect()).map(|owner| Target::Extension(owner, at))
}

pub(super) fn span(written: &str) -> Option<Span> {
    let parts: Vec<usize> = written.split(',').filter_map(|part| part.parse().ok()).collect();
    let [line, column, end_line, end_column, start, end] = parts[..] else {
        return None;
    };
    Span::new(line, column, end_line, end_column, start, end).ok()
}

#[cfg(test)]
mod tests {
    use super::super::dispatched::{apply, known};
    use super::super::spec::TaintSpec;
    use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, Span};

    const AT: &str = "ward:receiver:3,4,3,9,20,25";

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).expect("graph")
    }

    /// The call `qualifier.run(x)` that asks for the member rules, with `notes`.
    fn run(qualifier: &str, receiver: Option<&str>, notes: &[&str]) -> FlowSite {
        let annotations = std::iter::once("ward:lookup").chain(notes.iter().copied()).map(Into::into).collect();
        FlowSite {
            kind: FlowSiteKind::Call,
            name: "run".into(),
            qualifier: qualifier.into(),
            receiver_type: receiver.map(Into::into),
            annotations,
            arguments: vec![Span::NOWHERE].into(),
            span: Span::NOWHERE,
        }
    }

    /// The qualifier of `site`, a call in `Web#handle`, among the graphs that `declared` names,
    /// and its arguments.
    fn resolved(site: FlowSite, declared: &[&str]) -> (String, usize) {
        let mut graphs = vec![graph("Web#handle(0)", vec![site])];
        graphs.extend(declared.iter().map(|body| graph(body, Vec::new())));
        let renamed = apply(&graphs, &known(graphs.iter(), None), &TaintSpec::default());
        let found = &renamed[0].blocks()[0].sites[0];
        (found.qualifier.to_string(), found.arguments.len())
    }

    fn target(site: FlowSite, declared: &[&str]) -> String {
        resolved(site, declared).0
    }

    #[test]
    fn an_inherited_member_is_of_the_nearest_base_that_declares_it() {
        let declared = ["Web#ward:super:Mid", "Mid#ward:super:Root", "Root#run(1)"];
        assert_eq!(target(run("", None, &["ward:inherited"]), &declared), "Root");
        assert_eq!(target(run("this", None, &["ward:inherited"]), &declared), "Root");
        let nearer = ["Web#ward:super:Mid", "Mid#ward:super:Root", "Root#run(1)", "Mid#run(1)"];
        assert_eq!(target(run("", None, &["ward:inherited"]), &nearer), "Mid");
        let two = ["Web#ward:super:Mid", "Web#ward:super:Root", "Root#run(1)", "Mid#run(1)"];
        assert_eq!(target(run("", None, &["ward:inherited"]), &two), "", "two bases of one level");
        assert_eq!(target(run("", None, &[]), &declared), "", "a call that does not ask");
    }

    #[test]
    fn a_base_call_skips_the_type_of_the_caller() {
        let declared = ["Web#ward:super:Root", "Root#run(1)", "Web#run(1)"];
        assert_eq!(target(run("base", None, &["ward:base"]), &declared), "Root");
        assert_eq!(target(run("this", None, &["ward:inherited"]), &declared), "Web");
    }

    #[test]
    fn a_bare_call_is_of_the_one_static_import_that_declares_it() {
        let bare = |notes: &[&str]| run("", None, &[&["ward:inherited"], notes].concat());
        assert_eq!(target(bare(&["ward:static:Shell"]), &["Shell#run(1)"]), "Shell");
        assert_eq!(target(bare(&["ward:static:Shell", "ward:static:Other"]), &["Shell#run(1)"]), "Shell");
        assert_eq!(target(bare(&["ward:static:Shell", "ward:static:Other"]), &["Shell#run(1)", "Other#run(1)"]), "");
        assert_eq!(target(bare(&[]), &["#ward:static:Shell", "Shell#run(1)"]), "Shell", "a global one");
        assert_eq!(target(run("this", None, &["ward:inherited"]), &["#ward:static:Shell", "Shell#run(1)"]), "this");
    }

    #[test]
    fn a_receiver_takes_the_type_of_an_alias() {
        let site = || run("Short", Some("Short"), &[]);
        assert_eq!(target(site(), &["Short#ward:alias:Store", "Store#run(1)"]), "Store");
        assert_eq!(target(site(), &["Short#ward:alias:Store", "Short#ward:alias:Other", "Store#run(1)"]), "Short");
    }

    #[test]
    fn a_receiver_takes_the_type_of_a_member_of_the_caller_or_of_its_base() {
        let site = || run("store", None, &["ward:field:store"]);
        assert_eq!(target(site(), &["Web#ward:member:store:Store", "Store#run(1)"]), "Store");
        assert_eq!(target(site(), &["Web#ward:super:Base", "Base#ward:member:store:Store", "Store#run(1)"]), "Store");
        assert_eq!(target(site(), &["Elsewhere#ward:member:store:Store", "Store#run(1)"]), "store");
    }

    #[test]
    fn a_receiver_takes_the_type_that_the_method_that_made_it_returns() {
        let site = |made: &str| run("made", None, &[&format!("ward:returned:{made}")]);
        let factory = ["Factory#ward:returns:create/0:Store", "Store#run(1)", "Factory#create(0)"];
        assert_eq!(target(site("Factory#create/0"), &factory), "Store");
        assert_eq!(target(site("Factory#create/1"), &factory), "made", "another arity");
        assert_eq!(target(site("#create/0"), &["Web#ward:returns:create/0:Store", "Store#run(1)"]), "Store", "of the caller");
        let inherited = ["Sub#ward:super:Factory", "Factory#ward:returns:create/0:Store", "Store#run(1)"];
        assert_eq!(target(site("Sub#create/0"), &inherited), "Store");
        let hidden = ["Sub#ward:super:Factory", "Sub#create(0)", "Factory#ward:returns:create/0:Store", "Store#run(1)"];
        assert_eq!(target(site("Sub#create/0"), &hidden), "made", "a nearer method that gives no class");
        let aliased = ["Short#ward:alias:Factory", "Factory#ward:returns:create/0:Store", "Store#run(1)"];
        assert_eq!(target(site("Short#create/0"), &aliased), "Store");
    }

    #[test]
    fn a_known_receiver_reaches_its_base_and_its_only_implementor() {
        let site = || run("store", Some("Port"), &[]);
        assert_eq!(target(site(), &["Port#ward:super:Root", "Root#run(1)"]), "Root");
        assert_eq!(target(site(), &["Impl#ward:super:Port", "Impl#run(1)"]), "Impl");
        assert_eq!(target(site(), &["Impl#ward:super:Port", "Impl#run(1)", "Two#ward:super:Port", "Two#run(1)"]), "store");
    }

    #[test]
    fn an_extension_method_takes_the_receiver_as_its_first_argument() {
        let written = |kind: &str| run("value", None, &[&format!("ward:written:{kind}"), AT]);
        let extension = ["#ward:extension:run/2:Tools|string", "Tools#run(2)"];
        assert_eq!(resolved(written("string"), &extension), ("Tools".to_owned(), 2));
        assert_eq!(resolved(written("int"), &extension), ("value".to_owned(), 1), "another type");
        assert_eq!(resolved(run("value", None, &[AT]), &extension), ("value".to_owned(), 1), "no type");
        assert_eq!(resolved(run("value", None, &["ward:written:string"]), &extension), ("value".to_owned(), 1), "no receiver");
        assert_eq!(target(written("string"), &["#ward:extension:run/2:Tools|string"]), "value", "no method");
        let two = ["#ward:extension:run/2:Tools|string", "Tools#run(2)", "#ward:extension:run/2:More|string", "More#run(2)"];
        assert_eq!(target(written("string"), &two), "value");
        let base = ["Store#ward:super:Mid", "Mid#ward:super:Root", "#ward:extension:run/2:Tools|Root", "Tools#run(2)"];
        assert_eq!(resolved(run("value", Some("Store"), &[AT]), &base), ("Tools".to_owned(), 2));
        let own = ["Store#run(1)", "#ward:extension:run/2:Tools|Store", "Tools#run(2)"];
        assert_eq!(resolved(run("value", Some("Store"), &[AT]), &own), ("Store".to_owned(), 1), "a member wins");
    }

    #[test]
    fn a_receiver_span_is_read_from_its_six_numbers() {
        let span = super::span("3,4,5,6,20,25").expect("span");
        assert_eq!((span.start_line(), span.start_column(), span.end_line(), span.end_column(), span.start_offset(), span.end_offset()), (3, 4, 5, 6, 20, 25));
        assert!(super::span("3,4,5,6,20").is_none());
    }
}
