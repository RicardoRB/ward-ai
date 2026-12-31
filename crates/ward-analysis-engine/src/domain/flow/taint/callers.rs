//! What the callers of a method pass it: a value from a source that reaches an argument of a call
//! of a method of the project that carries that argument to a sink (its summary lists the
//! parameter). The project works this out once for every method (`of`), following the value from
//! method to method, and the file of a method reads it (`findings`) to report the sink at its own
//! line as well as at the call that passes the value (#639).
//!
//! A flow is reported in both files: at the call, where the file that makes it finds it, and at the
//! sink, where the file that holds the sink method does. The sink file reports only at a sink of
//! the specification, not at a call of a further method that carries the value on: that call is
//! the sink of the next file. A line that already has a finding of the rule is not reported a
//! second time.

use super::analysis;
use super::entry::TaintEntry;
use super::fields::{self, Fields};
use super::file::TaintFinding;
use super::local::{LocalMethod, MARK};
use super::spec::{Entries, TaintSpec};
use super::summary::{MethodSummary, ProjectSummaries, sink_entries, with_parameter_source};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use ward_analysis_api::domain::ir::{ControlFlowGraph, FlowStep};

/// The value that a caller passes to a parameter: the source it comes from, the method that passes
/// it and why the flow is not proven.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Caller {
    pub source: String,
    pub by: String,
    pub assumptions: Vec<String>,
}

/// For each method of the project (`owner#name/arity`), the parameters that callers pass a tainted
/// value to.
pub(super) type Callers = BTreeMap<String, BTreeMap<usize, Caller>>;

/// The methods whose parameters reach a sink, by name, with the entries that match their calls.
struct Targets(HashMap<String, Vec<(String, Vec<TaintEntry>)>>);

impl Targets {
    fn of(methods: &BTreeMap<String, LocalMethod>, summaries: &BTreeMap<String, MethodSummary>) -> Self {
        let mut by_name: HashMap<String, Vec<(String, Vec<TaintEntry>)>> = HashMap::new();
        for (key, method) in methods {
            let entries = summaries.get(key).map(|summary| sink_entries(method, summary)).unwrap_or_default();
            if !entries.is_empty() {
                by_name.entry(method.name.clone()).or_default().push((key.clone(), entries));
            }
        }
        Self(by_name)
    }

    /// The methods that the sink of `finding` is a call of, for the argument it holds.
    fn reached<'t>(&'t self, finding: &'t TaintFinding) -> impl Iterator<Item = &'t str> {
        self.0
            .get(finding.sink.name.as_str())
            .into_iter()
            .flatten()
            .filter(|(_, entries)| entries.iter().any(|entry| entry.matches(&finding.sink) && entry.arguments.contains(&finding.argument)))
            .map(|(key, _)| key.as_str())
    }
}

/// The callers of every method of `methods` that a value from a source of `spec` reaches, by
/// following each graph of `graphs` and then each method that a value reached. `summaries` tell
/// which parameters of a method reach a sink. A method of `changed` is read in place of the one of
/// its key in `methods`.
pub(super) fn of<'g>(
    graphs: impl IntoIterator<Item = Cow<'g, ControlFlowGraph>>,
    methods: &BTreeMap<String, LocalMethod>,
    changed: &BTreeMap<&str, &LocalMethod>,
    summaries: &BTreeMap<String, MethodSummary>,
    spec: &TaintSpec,
    fields: &Fields,
) -> Callers {
    let targets = Targets::of(methods, summaries);
    let mut found = Callers::new();
    if targets.0.is_empty() {
        return found;
    }
    let mut pending: VecDeque<(String, usize)> = VecDeque::new();
    for graph in graphs {
        let by = describe(&graph);
        let widened = fields::spec_for(&graph, spec, fields);
        for finding in analysis::run(&graph, &widened) {
            let caller = Caller { source: finding.source.clone(), by: by.clone(), assumptions: finding.assumptions.clone() };
            for key in targets.reached(&finding) {
                record(&mut found, &mut pending, key, finding.argument, caller.clone());
            }
        }
    }
    let seeded = with_parameter_source(spec);
    while let Some((key, index)) = pending.pop_front() {
        let Some(method) = changed.get(key.as_str()).copied().or_else(|| methods.get(&key)) else { continue };
        let parameters = method.parameters();
        let Some(parameter) = parameters.get(index).filter(|_| parameters.len() == method.arity) else { continue };
        let Some(passed) = found.get(&key).and_then(|at| at.get(&index)).cloned() else { continue };
        let marked = method.with_tainted_parameter(parameter);
        let by = describe(&method.graph);
        for finding in analysis::run(&marked, &fields::spec_for(&method.graph, &seeded, fields)) {
            if finding.source != MARK {
                continue;
            }
            let assumptions = joined(&passed.assumptions, &finding.assumptions);
            let caller = Caller { source: passed.source.clone(), by: by.clone(), assumptions };
            for next in targets.reached(&finding) {
                record(&mut found, &mut pending, next, finding.argument, caller.clone());
            }
        }
    }
    found
}

/// Notes that `caller` passes a value to the parameter `index` of the method `key`: the first
/// flow found, or a proven one in place of an assumed one.
fn record(found: &mut Callers, pending: &mut VecDeque<(String, usize)>, key: &str, index: usize, caller: Caller) {
    let at = found.entry(key.to_owned()).or_default();
    match at.get_mut(&index) {
        Some(known) => {
            if !known.assumptions.is_empty() && caller.assumptions.is_empty() {
                *known = caller;
            }
        }
        None => {
            at.insert(index, caller);
            pending.push_back((key.to_owned(), index));
        }
    }
}

fn joined(first: &[String], second: &[String]) -> Vec<String> {
    first.iter().chain(second).cloned().collect::<BTreeSet<_>>().into_iter().collect()
}

/// `Owner.name` of the method that `graph` is the body of, else its body name.
fn describe(graph: &ControlFlowGraph) -> String {
    match LocalMethod::signature(graph) {
        Some(signature) if !signature.owner.is_empty() => format!("{}.{}", signature.owner, signature.name),
        Some(signature) => signature.name,
        None => graph.body().to_owned(),
    }
}

/// The key `owner#name/arity` of the method that `graph` is the body of, when it has an owner.
pub(super) fn key_of(graph: &ControlFlowGraph) -> Option<String> {
    let signature = LocalMethod::signature(graph).filter(|signature| !signature.owner.is_empty())?;
    Some(format!("{}#{}", signature.owner, signature.name_key()))
}

/// The lines that already have a finding, and which findings are reported at all.
pub(super) struct Reporting<'a> {
    pub(super) reported: &'a mut BTreeSet<usize>,
    pub(super) reportable: &'a dyn Fn(&TaintFinding) -> bool,
}

/// The findings at the sinks of the methods of `graphs` that callers pass a tainted value to,
/// except on a line in `reported`, which they add to. `own` are the graphs marked for the rule, in
/// the same order, and `spec` the specification the file runs with; the sink must be one of
/// `declared`'s own entries.
pub(super) fn findings(
    graphs: &[ControlFlowGraph],
    own: &[ControlFlowGraph],
    declared: &TaintSpec,
    spec: &TaintSpec,
    fields: &Fields,
    project: &ProjectSummaries,
    reporting: Reporting<'_>,
) -> Vec<TaintFinding> {
    let mut found = Vec::new();
    if !project.has_callers() {
        return found;
    }
    let mut seeded: Option<TaintSpec> = None;
    for (graph, marked) in graphs.iter().zip(own) {
        let Some(passed) = key_of(graph).and_then(|key| project.callers_of(&key, graph)) else { continue };
        let Some(method) = LocalMethod::parse(marked) else { continue };
        let parameters = method.parameters();
        if parameters.len() != method.arity {
            continue;
        }
        let seeded = seeded.get_or_insert_with(|| with_parameter_source(spec));
        for (index, caller) in passed {
            let Some(parameter) = parameters.get(*index) else { continue };
            let widened = fields::spec_for(graph, seeded, fields);
            for finding in analysis::run(&method.with_tainted_parameter(parameter), &widened) {
                if finding.source == MARK && at_declared_sink(declared, &finding) && (reporting.reportable)(&finding) && reporting.reported.insert(finding.sink.span.start_line()) {
                    found.push(at_sink(finding, caller));
                }
            }
        }
    }
    found
}

fn at_declared_sink(declared: &TaintSpec, finding: &TaintFinding) -> bool {
    declared
        .matching(Entries::Sinks, &finding.sink)
        .any(|entry| finding.sink.kind == ward_analysis_api::domain::ir::FlowSiteKind::StringBuild || entry.arguments.contains(&finding.argument))
}

/// `finding`, a flow from a parameter, as the flow from the source that `caller` passes.
fn at_sink(finding: TaintFinding, caller: &Caller) -> TaintFinding {
    let mut path = finding.path;
    if let Some(first) = path.first_mut() {
        *first = FlowStep {
            message: format!("source: {} (passed by {})", caller.source, caller.by),
            ..first.clone()
        };
    }
    TaintFinding {
        source: caller.source.clone(),
        path,
        assumptions: joined(&caller.assumptions, &finding.assumptions),
        ..finding
    }
}
