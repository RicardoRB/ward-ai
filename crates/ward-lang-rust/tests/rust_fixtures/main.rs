//! The Rust rules against the committed fixtures.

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

mod certainty;
mod common;
mod fixtures;
mod corpus;
mod corpus_project;
mod dependency;
mod security;
mod sharing;
mod test_scope;
mod api_compat;
mod unknown_types;
mod std_receivers;
mod fact_refinements;
