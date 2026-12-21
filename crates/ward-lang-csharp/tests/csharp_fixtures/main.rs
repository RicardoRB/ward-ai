//! Every implemented C# rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/csharp/<rule>/`) and reports exactly the positions of `expected.txt`, as
//! `RuleCatalogFixturesTest` checks them on the Java side. `common` holds the engine and the rule
//! files, `project` the settings a fixture is built in, `fixtures` the fixture run, `corpus` the
//! corpora run and `size_checks` the messages and the `else` handling of the size checks.

#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures.rs"]
mod rule_fixtures;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_case.rs"]
mod rule_fixtures_case;
#[path = "../../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;

mod common;
mod corpus;
mod fixtures;
mod project;
mod size_checks;
