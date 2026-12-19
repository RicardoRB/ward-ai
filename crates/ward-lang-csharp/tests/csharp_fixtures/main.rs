//! Every implemented C# rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/csharp/<rule>/`) and reports exactly the positions of `expected.txt`, as
//! `RuleCatalogFixturesTest` checks them on the Java side. `common` holds the engine and the rule
//! files, `project` the settings a fixture is built in, `fixtures` the fixture run and `corpus`
//! the corpora run.

mod common;
mod corpus;
mod fixtures;
mod project;
