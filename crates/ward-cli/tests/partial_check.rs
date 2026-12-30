//! #1406: the check after an edit (`ward check --profile edit --path <p>`) reports for the edited
//! files what a full check reports for them, apart from the rules over the whole project, which
//! wait; and what it leaves in the cache is what a full check would write.
#![forbid(unsafe_code)]

#[path = "support/copy_tree.rs"]
mod copy_tree;
#[path = "support/edited_project.rs"]
mod edited_project;
#[path = "support/method_edits.rs"]
mod method_edits;
#[path = "support/ward_run.rs"]
mod ward_run;
#[path = "partial_check/csharp_declarations.rs"]
mod csharp_declarations;
#[path = "partial_check/defaults.rs"]
mod defaults;
#[path = "partial_check/flows.rs"]
mod flows;
#[path = "partial_check/free_functions.rs"]
mod free_functions;
#[path = "partial_check/initialised.rs"]
mod initialised;
#[path = "support/jvm_index_cases.rs"]
mod jvm_index_cases;
#[path = "partial_check/jvm_index.rs"]
mod jvm_index;
#[path = "partial_check/language_groups.rs"]
mod language_groups;

#[path = "partial_check/languages.rs"]
mod languages;
#[path = "partial_check/methods.rs"]
mod methods;
#[path = "partial_check/own_methods.rs"]
mod own_methods;
#[path = "partial_check/project.rs"]
mod project;
#[path = "partial_check/python_facts.rs"]
mod python_facts;
#[path = "partial_check/rust_bodies.rs"]
mod rust_bodies;
#[path = "partial_check/rust_early_load.rs"]
mod rust_early_load;
#[path = "partial_check/rust_edit_back.rs"]
mod rust_edit_back;
#[path = "partial_check/rust_resolution.rs"]
mod rust_resolution;
#[path = "partial_check/rust_targets.rs"]
mod rust_targets;
#[path = "partial_check/scenarios.rs"]
mod scenarios;
#[path = "partial_check/stored_rounds.rs"]
mod stored_rounds;
#[path = "partial_check/typescript_never.rs"]
mod typescript_never;
