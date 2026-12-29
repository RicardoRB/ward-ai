//! Methods that validate a parameter: a method that returns true only for a value of a parameter
//! that has a property, such as a URL whose host is the host of the request. The frontend proves
//! the property in the body and marks each return of the body with a site named
//! `<validated-return>`, whose qualifier is the parameter and whose first annotation is what the
//! body proves. A mark is `safe` when the return gives no value that the check did not prove, and
//! `calls` when it gives the result of validators called on a value of the parameter: its
//! arguments pair the span of each such call with the span of the argument. The method validates
//! the parameter when it has marks and each `calls` mark has a call to a method that validates
//! that argument.

use super::entry::TaintEntry;
use super::local::LocalMethod;
use super::spec::TaintSpec;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowSite, FlowSiteKind, Span};

/// The name of the site that marks a return of a body that validates a parameter.
pub(super) const RETURN: &str = "<validated-return>";
const SAFE: &str = "safe";
const PAIR: usize = 2;

/// What each method proves, by method key, kind and parameter positions.
pub(super) type Validated = BTreeMap<String, BTreeSet<usize>>;

/// The kinds a specification trusts: its validated sanitizers that no method of a file named.
pub(super) fn kinds(spec: &TaintSpec) -> BTreeSet<String> {
    spec.sanitizers
        .iter()
        .filter(|entry| entry.kind == FlowSiteKind::Validated)
        .map(|entry| entry.name.clone())
        .filter(|name| !name.contains(':'))
        .collect()
}

/// What each validated kind says the method proves, by parameter; `previous` holds what the last
/// round found for every method, by key.
pub(super) fn of(
    method: &LocalMethod,
    kinds: &BTreeSet<String>,
    methods: &BTreeMap<String, LocalMethod>,
    previous: &BTreeMap<String, Validated>,
) -> Validated {
    kinds
        .iter()
        .filter(|what| marked(&method.graph, what))
        .filter_map(|what| {
            let known: BTreeMap<&String, &BTreeSet<usize>> = previous
                .iter()
                .filter_map(|(key, found)| found.get(what).map(|set| (key, set)))
                .collect();
            let found = parameters(method, what, methods, &known);
            (!found.is_empty()).then(|| (what.clone(), found))
        })
        .collect()
}

fn marked(graph: &ControlFlowGraph, what: &str) -> bool {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .any(|site| site.name == RETURN && site.annotations.iter().any(|a| a == what))
}

fn parameters(
    method: &LocalMethod,
    what: &str,
    methods: &BTreeMap<String, LocalMethod>,
    known: &BTreeMap<&String, &BTreeSet<usize>>,
) -> BTreeSet<usize> {
    let parameters = method.parameters();
    if parameters.len() != method.arity {
        return BTreeSet::new();
    }
    parameters
        .iter()
        .enumerate()
        .filter(|(_, parameter)| {
            let marks = marks(&method.graph, parameter, what);
            !marks.is_empty()
                && marks
                    .iter()
                    .all(|mark| proved(&method.graph, mark, methods, known))
        })
        .map(|(index, _)| index)
        .collect()
}

fn marks<'a>(graph: &'a ControlFlowGraph, parameter: &str, what: &str) -> Vec<&'a FlowSite> {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .filter(|site| {
            site.name == RETURN
                && site.qualifier == parameter
                && site.annotations.iter().any(|a| a == what)
        })
        .collect()
}

fn proved(
    graph: &ControlFlowGraph,
    mark: &FlowSite,
    methods: &BTreeMap<String, LocalMethod>,
    known: &BTreeMap<&String, &BTreeSet<usize>>,
) -> bool {
    if mark.annotations.iter().any(|a| a == SAFE) {
        return true;
    }
    (0..mark.arguments.len() / PAIR).any(|pair| {
        let call = mark.arguments[pair * PAIR];
        let argument = mark.arguments[pair * PAIR + 1];
        validates(graph, call, argument, methods, known)
    })
}

fn validates(
    graph: &ControlFlowGraph,
    call: Span,
    argument: Span,
    methods: &BTreeMap<String, LocalMethod>,
    known: &BTreeMap<&String, &BTreeSet<usize>>,
) -> bool {
    graph
        .blocks()
        .iter()
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.kind == FlowSiteKind::Call && site.span == call)
        .filter_map(|site| {
            site.arguments
                .iter()
                .position(|candidate| *candidate == argument)
                .map(|index| (site, index))
        })
        .any(|(site, index)| {
            methods.values().any(|method| {
                calls(method, site)
                    && known
                        .get(&method.key())
                        .is_some_and(|set| set.contains(&index))
            })
        })
}

/// Whether `site` is a call of `method`: same arity and one of the method's qualifiers.
pub(super) fn calls(method: &LocalMethod, site: &FlowSite) -> bool {
    method.arity == site.arguments.len()
        && method.qualifiers().into_iter().any(|qualifier| {
            TaintEntry::new(
                FlowSiteKind::Call,
                method.name.clone(),
                method.receiver().filter(|owner| *owner == qualifier),
                Some(qualifier),
                Vec::new(),
            )
            .matches(site)
        })
}

/// The name of the use of an argument that a validator of `what` proves.
fn use_name(what: &str, function: &str, index: usize) -> String {
    format!("{what}:{function}@{index}")
}

/// The entry that trusts the uses of an argument that the method validates for `what`.
pub(super) fn use_entry(
    method: &LocalMethod,
    receiver: Option<String>,
    qualifier: &str,
    what: &str,
    index: usize,
) -> TaintEntry {
    TaintEntry::new(
        FlowSiteKind::Validated,
        use_name(what, &method.name, index),
        receiver,
        Some(qualifier.to_owned()),
        Vec::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{
        AccessKind, BasicBlock, FlowEdge, FlowEdgeKind, VariableAccess,
    };

    fn span(from: usize, to: usize) -> Span {
        Span::new(1, from + 1, 1, to + 1, from, to).expect("span")
    }

    fn site(kind: FlowSiteKind, name: &str, qualifier: &str, notes: &[&str]) -> FlowSite {
        FlowSite {
            kind,
            name: name.into(),
            qualifier: qualifier.into(),
            receiver_type: None,
            annotations: notes.iter().map(|note| (*note).into()).collect(),
            arguments: Default::default(),
            span: span(0, 1),
        }
    }

    fn method(body: &str, sites: Vec<FlowSite>) -> LocalMethod {
        let parameter = VariableAccess {
            name: "u".into(),
            kind: AccessKind::Parameter,
            span: span(2, 3),
            declaration: span(2, 3),
        };
        let entry = BasicBlock {
            id: 0,
            nodes: Vec::new().into(),
            successors: vec![FlowEdge {
                target: 1,
                kind: FlowEdgeKind::Normal,
            }],
            accesses: vec![parameter],
            sites,
        };
        let exit = BasicBlock {
            id: 1,
            nodes: Vec::new().into(),
            successors: Vec::new(),
            accesses: Vec::new(),
            sites: Vec::new(),
        };
        let graph =
            ControlFlowGraph::new(body, span(0, 9), vec![entry, exit], 0, 1).expect("graph");
        LocalMethod::parse(&graph).expect("method")
    }

    fn kinds() -> BTreeSet<String> {
        BTreeSet::from(["host".to_owned()])
    }

    #[test]
    fn a_kind_is_trusted_when_no_method_names_it() {
        let mut spec = TaintSpec::default();
        spec.sanitizers.push(TaintEntry::new(
            FlowSiteKind::Validated,
            "host",
            None,
            None,
            Vec::new(),
        ));
        spec.sanitizers.push(TaintEntry::new(
            FlowSiteKind::Validated,
            "host:ok@0",
            None,
            None,
            Vec::new(),
        ));
        assert_eq!(kinds_of(&spec), kinds());
    }

    fn kinds_of(spec: &TaintSpec) -> BTreeSet<String> {
        super::kinds(spec)
    }

    #[test]
    fn a_safe_return_proves_the_parameter() {
        let safe = site(FlowSiteKind::Call, RETURN, "u", &["host", SAFE]);
        let ok = method("m#ok(1)", vec![safe]);
        let methods = BTreeMap::from([(ok.key(), ok.clone())]);
        let found = of(&ok, &kinds(), &methods, &BTreeMap::new());
        assert_eq!(found["host"], BTreeSet::from([0]));
        let entry = use_entry(&ok, None, "", "host", 0);
        assert_eq!(entry.name, "host:ok@0");
        assert_eq!(entry.kind, FlowSiteKind::Validated);
    }

    #[test]
    fn a_return_the_frontend_could_not_prove_proves_nothing() {
        let unproven = site(FlowSiteKind::Call, RETURN, "u", &["host"]);
        let ok = method("m#ok(1)", vec![unproven]);
        let methods = BTreeMap::from([(ok.key(), ok.clone())]);
        assert!(of(&ok, &kinds(), &methods, &BTreeMap::new()).is_empty());
        let unmarked = method("m#plain(1)", Vec::new());
        assert!(of(&unmarked, &kinds(), &methods, &BTreeMap::new()).is_empty());
    }

    #[test]
    fn a_return_of_validator_calls_needs_a_validator_that_the_last_round_found() {
        let (whole, argument) = (span(4, 8), span(5, 6));
        let mut mark = site(FlowSiteKind::Call, RETURN, "u", &["host", "calls"]);
        mark.arguments = vec![whole, argument].into();
        let mut inner_call = site(FlowSiteKind::Call, "inner", "", &[]);
        inner_call.span = whole;
        inner_call.arguments = vec![argument].into();
        let outer = method("m#outer(1)", vec![mark, inner_call]);
        let inner = method("m#inner(1)", Vec::new());
        let methods = BTreeMap::from([(outer.key(), outer.clone()), (inner.key(), inner.clone())]);
        assert!(of(&outer, &kinds(), &methods, &BTreeMap::new()).is_empty());
        let known = BTreeMap::from([(
            inner.key(),
            BTreeMap::from([("host".to_owned(), BTreeSet::from([0]))]),
        )]);
        let found = of(&outer, &kinds(), &methods, &known);
        assert_eq!(found["host"], BTreeSet::from([0]));
    }
}
