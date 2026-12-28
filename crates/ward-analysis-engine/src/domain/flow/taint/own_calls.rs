//! A call of a method that the project declares is that method, not a library's: an entry that
//! names only the method does not match it, and its body is analysed as any other. The lowering says
//! which type or module the source names (`DECLARED_IN`), so only the languages that write it are
//! read this way, and the mark depends on no specification. A call of a receiver of unknown type,
//! and a type that does not itself declare the method, stay as they are.

use super::local::LocalMethod;
use super::unfollowed::Declared;
use ward_analysis_api::domain::ir::{BasicBlock, ControlFlowGraph, FlowSite, FlowSiteKind, DECLARED_IN, DECLARED_IN_SELF};

/// The annotation of a call of a method that the project declares.
const OWN: &str = "ward:own-call";
const INITIALIZER: &str = "init";

/// Whether `site` is marked as a call of the project's own method.
pub(super) fn is_own(site: &FlowSite) -> bool {
    site.annotations.iter().any(|a| a == OWN)
}

/// The graph with each call of a method that `declared` holds marked.
pub(super) fn apply(graph: &ControlFlowGraph, declared: &Declared) -> ControlFlowGraph {
    let caller = LocalMethod::owner_of(graph).unwrap_or_default();
    let unmarked = |site: &FlowSite| !is_own(site) && is_declared(site, &caller, declared);
    // a graph with no call to mark is shared, not copied
    if !graph.blocks().iter().flat_map(|block| block.sites.iter()).any(unmarked) {
        return graph.clone();
    }
    let blocks: Vec<BasicBlock> = graph
        .blocks()
        .iter()
        .map(|block| {
            let mut marked = block.clone();
            marked.sites.iter_mut().filter(|site| unmarked(site)).for_each(|site| site.annotations.push(OWN.to_owned()));
            marked
        })
        .collect();
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).unwrap_or_else(|_| graph.clone())
}

/// Whether the project declares the method that `site`, in a body of `caller`, names. A call of the
/// enclosing type may also be of a function that nothing owns, or of an initializer of a type.
fn is_declared(site: &FlowSite, caller: &str, declared: &Declared) -> bool {
    if site.kind != FlowSiteKind::Call {
        return false;
    }
    let Some(named) = site.annotations.iter().find_map(|a| a.strip_prefix(DECLARED_IN)) else {
        return false;
    };
    let key = LocalMethod::key_of(&site.name, site.arguments.len());
    if named != DECLARED_IN_SELF {
        return declared.has_member(named, &key);
    }
    let created = site.name.split('(').next().filter(|name| name.starts_with(char::is_uppercase));
    !caller.is_empty() && declared.has_member(caller, &key)
        || declared.has_member("", &key)
        || created.is_some_and(|name| declared.has_member(name, &LocalMethod::key_of(INITIALIZER, site.arguments.len())))
}

#[cfg(test)]
mod tests {
    use super::super::entry::TaintEntry;
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn graph(body: &str, sites: Vec<FlowSite>) -> ControlFlowGraph {
        let mut blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        blocks[0].sites = sites;
        ControlFlowGraph::new(body, Span::NOWHERE, blocks, 0, 1).unwrap()
    }

    fn call(name: &str, named: &str) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: name.to_owned(),
            qualifier: String::new(),
            receiver_type: None,
            annotations: vec![format!("{DECLARED_IN}{named}")],
            arguments: vec![Span::NOWHERE],
            span: Span::NOWHERE,
        }
    }

    fn declared() -> Declared {
        let bodies = ["Db#query(1)", "free(1)", "Page#init(1)", "Page#open(1)"].map(|body| graph(body, Vec::new()));
        Declared::of(bodies.iter(), None)
    }

    fn marked(caller: &str, site: FlowSite) -> bool {
        is_own(&apply(&graph(caller, vec![site]), &declared()).blocks()[0].sites[0])
    }

    #[test]
    fn a_call_is_the_projects_own_only_where_the_project_declares_it() {
        assert!(marked("run(0)", call("query", "Db")), "a named type");
        assert!(!marked("run(0)", call("query", "Other")), "another type");
        assert!(!marked("run(0)", call("open", "Db")), "a method the type does not declare");
        assert!(marked("Page#show(0)", call("open", DECLARED_IN_SELF)), "the enclosing type");
        assert!(marked("Page#show(0)", call("free", DECLARED_IN_SELF)), "a function that nothing owns");
        assert!(marked("run(0)", call("Page(at:)", DECLARED_IN_SELF)), "an initializer");
        assert!(!marked("Page#show(0)", call("query", DECLARED_IN_SELF)), "another type's method");
        assert!(!marked("run(0)", FlowSite { annotations: Vec::new(), ..call("free", "") }), "a site that names nothing");
    }

    #[test]
    fn an_entry_by_name_alone_does_not_match_the_projects_own_method() {
        let by_name = TaintEntry::new(FlowSiteKind::Call, "query", None, None, vec![0]);
        let qualified = TaintEntry::new(FlowSiteKind::Call, "query", None, Some(String::new()), vec![0]);
        let site = apply(&graph("run(0)", vec![call("query", "Db")]), &declared()).blocks()[0].sites[0].clone();
        assert!(by_name.matches(&call("query", "Db")) && !by_name.matches(&site));
        assert!(qualified.matches(&site), "an entry that says where the method is");
    }
}
