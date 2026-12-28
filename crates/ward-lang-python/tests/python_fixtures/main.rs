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

mod ancestor_boundary;
mod class_defaults;
mod class_members;
mod common;
mod corpus;
mod fixtures;
mod dunder_names;
mod flask_imports;
mod flow_helpers;
mod fragile_checks;
mod import_follows;
mod overrides;
mod partner_guards;
mod path_guards;
mod rule_contract;
mod scenarios;
mod shared_work;
mod signature_decorators;
