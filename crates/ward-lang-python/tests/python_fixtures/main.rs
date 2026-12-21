//! The Python rules against the committed fixtures, the framework scenarios and the corpora.

#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures.rs"]
mod rule_fixtures;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_case.rs"]
mod rule_fixtures_case;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_project.rs"]
mod rule_fixtures_project;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_sweep.rs"]
mod rule_fixtures_sweep;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_views.rs"]
mod rule_fixtures_views;

mod common;
mod corpus;
mod fixtures;
mod fragile_checks;
mod overrides;
mod rule_contract;
mod scenarios;
