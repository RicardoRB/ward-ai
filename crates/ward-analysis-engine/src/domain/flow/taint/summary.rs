//! The summaries of the methods of one file: what a method returns, which of its parameters reach
//! a sink and whether its result is clean whatever it is passed. A round of summaries runs the
//! analysis of each method with the summaries of the round before added to the specification.
//!
//! A method that proves a parameter for a validated kind (see `validating`) also has a summary.

use super::analysis;
use super::entry::TaintEntry;
use super::local::{LocalMethod, MARK};
use super::returns::returns_value;
use super::spans::{has_sink, has_source, may_reach_sink};
use super::spec::TaintSpec;
use super::validating::{self, Validated};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::FlowSiteKind;

/// How many rounds of summaries run, which also bounds recursion.
const MAX_ROUNDS: usize = 4;

/// What the callers of one method need to know about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MethodSummary {
    pub returns_taint: bool,
    pub sink_parameters: BTreeSet<usize>,
    pub clean_result: bool,
    pub validated: Validated,
    pub return_assumptions: Vec<String>,
    pub sink_assumptions: Vec<String>,
}

/// The specification plus the entries that the summaries of the methods of `own` give, or the
/// specification itself when no method can have a summary.
pub(super) fn summarized(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    own: &[ward_analysis_api::domain::ir::ControlFlowGraph],
) -> TaintSpec {
    let relevant = methods
        .values()
        .any(|method| has_source(&method.graph, spec) || may_reach_sink(&method.graph, spec))
        || own
        .iter()
        .any(|graph| has_source(graph, spec) && has_sink(graph, spec));
    if !relevant {
        return spec.clone();
    }
    let mut known = BTreeMap::new();
    for _ in 0..MAX_ROUNDS {
        let next = summarize(&derived(spec, methods, &known), methods, &known);
        if next == known {
            break;
        }
        known = next;
    }
    derived(spec, methods, &known)
}

fn summarize(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    previous: &BTreeMap<String, MethodSummary>,
) -> BTreeMap<String, MethodSummary> {
    let seeded = with_parameter_source(spec);
    let kinds = validating::kinds(spec);
    let validating: BTreeMap<String, Validated> = previous
        .iter()
        .map(|(key, summary)| (key.clone(), summary.validated.clone()))
        .collect();
    methods
        .iter()
        .filter_map(|(key, method)| {
            let validated = validating::of(method, &kinds, methods, &validating);
            of(method, spec, &seeded, validated).map(|summary| (key.clone(), summary))
        })
        .collect()
}

fn of(
    method: &LocalMethod,
    spec: &TaintSpec,
    seeded: &TaintSpec,
    validated: Validated,
) -> Option<MethodSummary> {
    let returned = analysis::returned(&method.graph, spec);
    let flows = sink_flows(method, seeded);
    let clean = returned.is_none() && flows.is_empty() && clean_result(method, seeded);
    if returned.is_none() && !clean && flows.is_empty() && validated.is_empty() {
        return None;
    }
    Some(MethodSummary {
        returns_taint: returned.is_some(),
        sink_parameters: flows.keys().copied().collect(),
        clean_result: clean,
        validated,
        return_assumptions: returned.map(|taint| taint.assumptions).unwrap_or_default(),
        sink_assumptions: sink_assumptions(&flows),
    })
}

/// The parameters that reach a sink, each with the assumptions of its best flow.
fn sink_flows(method: &LocalMethod, seeded: &TaintSpec) -> BTreeMap<usize, Vec<String>> {
    let parameters = method.parameters();
    let mut sinks = BTreeMap::new();
    if parameters.len() != method.arity || !may_reach_sink(&method.graph, seeded) {
        return sinks;
    }
    for (index, parameter) in parameters.iter().enumerate() {
        let marked = method.with_tainted_parameter(parameter);
        let best = analysis::run(&marked, seeded)
            .into_iter()
            .filter(|finding| finding.source == MARK)
            .map(|finding| finding.assumptions)
            .min_by_key(Vec::len);
        if let Some(assumed) = best {
            sinks.insert(index, assumed);
        }
    }
    sinks
}

/// The assumptions of a method's sink entry, which lists all its sink parameters.
fn sink_assumptions(flows: &BTreeMap<usize, Vec<String>>) -> Vec<String> {
    if flows.values().any(Vec::is_empty) {
        return Vec::new();
    }
    let all: BTreeSet<&String> = flows.values().flatten().collect();
    all.into_iter().cloned().collect()
}

/// Whether a call of the method gives a clean value whatever it is passed: it returns a value and
/// no parameter reaches a returned value.
fn clean_result(method: &LocalMethod, seeded: &TaintSpec) -> bool {
    let parameters = method.parameters();
    if parameters.is_empty() || parameters.len() != method.arity || !returns_value(&method.graph) {
        return false;
    }
    parameters.iter().all(|parameter| {
        analysis::returned(&method.with_tainted_parameter(parameter), seeded).is_none()
    })
}

fn with_parameter_source(spec: &TaintSpec) -> TaintSpec {
    let mut seeded = spec.clone();
    seeded.sources.push(TaintEntry::new(
        FlowSiteKind::Parameter,
        MARK,
        None,
        None,
        Vec::new(),
    ));
    seeded
}

/// The specification plus a source, sink or sanitizer entry per summarized method and qualifier.
fn derived(
    spec: &TaintSpec,
    methods: &BTreeMap<String, LocalMethod>,
    summaries: &BTreeMap<String, MethodSummary>,
) -> TaintSpec {
    let mut all = spec.clone();
    for (key, method) in methods {
        let Some(summary) = summaries.get(key) else {
            continue;
        };
        for qualifier in method.qualifiers() {
            // a call of a function of another module names that module as its receiver type
            let receiver = method.receiver().filter(|owner| *owner == qualifier);
            let call = |arguments: Vec<usize>| {
                TaintEntry::new(
                    FlowSiteKind::Call,
                    method.name.clone(),
                    receiver.clone(),
                    Some(qualifier.clone()),
                    arguments,
                )
            };
            if summary.returns_taint {
                all.sources
                    .push(call(Vec::new()).assuming(summary.return_assumptions.clone()));
            }
            if summary.clean_result {
                all.sanitizers.push(call(Vec::new()));
            }
            if !summary.sink_parameters.is_empty() {
                let arguments = summary.sink_parameters.iter().copied().collect();
                all.sinks
                    .push(call(arguments).assuming(summary.sink_assumptions.clone()));
            }
            for (what, parameters) in &summary.validated {
                for index in parameters {
                    all.sanitizers.push(validating::use_entry(
                        method,
                        receiver.clone(),
                        &qualifier,
                        what,
                        *index,
                    ));
                }
            }
        }
    }
    all
}
