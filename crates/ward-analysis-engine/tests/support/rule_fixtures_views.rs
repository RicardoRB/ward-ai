//! Every view of the engine over the units of a fixture: the rule run, the project view, the
//! symbols pass and the duplicate-code view. A fixture test includes this file with `#[path]` at the
//! root of its crate, as `rule_fixtures_views`.

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisFinding, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The findings of `rule` over `units` and the other `files` of the project in every view, or `"not run"` when the rule run did not.
pub fn all_findings(
    engine: &RuleEngine,
    units: &[SourceUnit],
    supports: &[FrontendSupport],
    rule: &RuleDefinition,
    dependencies: &[DependencySupport],
    files: &BTreeMap<String, String>,
) -> Result<Vec<AnalysisFinding>, String> {
    let rules = std::slice::from_ref(rule);
    let result = engine.run(units, supports, rules);
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    let mut found = result.findings().to_vec();
    found.extend(engine.run_project(units, supports, rules));
    found.extend(engine.run_symbols(units, supports, dependencies, rules, files));
    found.extend(engine.run_duplicates(units, supports, rules));
    Ok(found)
}
