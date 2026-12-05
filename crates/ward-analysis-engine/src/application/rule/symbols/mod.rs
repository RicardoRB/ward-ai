//! The rules that read the summaries of the whole project: unused definitions and import cycles.
//! Every file is summarized once, the language resolves the summaries into dependency edges, and
//! each rule reads what it needs.

mod accessibility;
mod cyclic;
mod unused;

use super::body::RuleBody;
use super::frontend::FrontendSupport;
use crate::domain::rule::RuleDefinition;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisFinding, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;

/// Whether `rule` reads the summaries of the project: its check is `unused-definition` or
/// `cyclic-import`.
#[must_use]
pub fn is_symbols_rule(rule: &RuleDefinition) -> bool {
    unused::is_rule(rule) || accessibility::is_rule(rule) || cyclic::is_rule(rule)
}

/// The findings of the symbols rules among `rules`, over the summaries of `units`; `files` are the
/// other files of the project (templates) by path.
pub(super) fn run(
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
    rules: &[RuleDefinition],
    files: &BTreeMap<String, String>,
) -> Vec<AnalysisFinding> {
    let chosen: Vec<&RuleDefinition> = rules
        .iter()
        .filter(|rule| is_symbols_rule(rule) && has_check(rule))
        .collect();
    if chosen.is_empty() {
        return Vec::new();
    }
    let summaries = summaries(units, frontends, dependencies);
    let edges = edges(units, dependencies, &summaries);
    let unused: Vec<&RuleDefinition> = chosen
        .iter()
        .copied()
        .filter(|r| unused::is_rule(r))
        .collect();
    let mut findings = unused::findings(&unused, &summaries, files);
    let module_of = |path: &str| {
        let language = units.iter().find(|unit| unit.path() == path)?.language();
        dependencies.iter().find(|support| support.language == language)?.resolver.module_of(path)
    };
    for rule in chosen.iter().filter(|rule| accessibility::is_rule(rule)) {
        findings.extend(accessibility::findings(rule, &summaries, &module_of));
    }
    for rule in chosen.iter().filter(|rule| cyclic::is_rule(rule)) {
        findings.extend(cyclic::findings(rule, &edges));
    }
    findings
}

/// The rule body names a check that is one of the symbols checks; Swift names its own.
fn has_check(rule: &RuleDefinition) -> bool {
    RuleBody::parse(rule.body())
        .and_then(|body| body.required("check").map_err(|error| error.for_check("")))
        .is_ok_and(|check| matches!(check.as_str(), "unused-definition" | "swift-unused-definition" | "cyclic-import"))
}

/// The summary of each unit of a language that has dependency support; a unit that does not parse
/// has none.
pub(in crate::application::rule) fn summaries(
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
) -> BTreeMap<String, FileSummary> {
    let mut summaries = BTreeMap::new();
    for unit in units {
        let support = dependencies.iter().find(|d| d.language == unit.language());
        let frontend = frontends.iter().find(|f| f.language() == unit.language());
        let (Some(support), Some(frontend)) = (support, frontend) else {
            continue;
        };
        let Some(parsed) = frontend.parse(unit) else {
            continue;
        };
        if parsed.diagnostics.is_empty() {
            summaries.insert(
                unit.path().to_owned(),
                support.summarizer.summarize(unit, &parsed.tree),
            );
        }
    }
    summaries
}

/// The dependency edges between the files of `units`, as the languages resolve their summaries.
pub(in crate::application::rule) fn edges(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    summaries: &BTreeMap<String, FileSummary>,
) -> Vec<ward_analysis_api::domain::ir::DependencyEdge> {
    dependencies
        .iter()
        .flat_map(|support| {
            let of_language: Vec<FileSummary> = units
                .iter()
                .filter(|unit| unit.language() == support.language)
                .filter_map(|unit| summaries.get(unit.path()).cloned())
                .collect();
            support.resolver.resolve(&of_language)
        })
        .collect()
}
