//! The declarative checks that only Rust rules use, and the providers a Rust run registers.
//! Each group of checks is a module that names its checks; the provider only joins the groups.
mod control_flow;
mod docs;
mod excused;
mod exemptions;
mod factories;
mod facts;
mod flag_parameter;
mod formatting;
mod generics;
mod items;
mod magic_number;
mod names;
mod safety;
mod too_many_methods;
mod typed;
mod versions;
pub mod taint;

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{CheckFactory, CheckGroup, CheckProvider, CoreCheckProvider};

/// The checks of the Rust module.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustCheckProvider;

impl CheckProvider for RustCheckProvider {
    fn name(&self) -> &str {
        "rust"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        let mut groups = vec![
            CheckGroup::new("control_flow", control_flow::checks()),
            CheckGroup::new("docs", docs::checks()),
            CheckGroup::new("excused", excused::checks()),
            CheckGroup::new("exemptions", exemptions::checks()),
            CheckGroup::new("flag_parameter", flag_parameter::checks()),
            CheckGroup::new("formatting", formatting::checks()),
            CheckGroup::new("generics", generics::checks()),
            CheckGroup::new("items", items::checks()),
            CheckGroup::new("magic_number", magic_number::checks()),
            CheckGroup::new("names", names::checks()),
            CheckGroup::new("safety", safety::checks()),
            CheckGroup::new("too_many_methods", too_many_methods::checks()),
            CheckGroup::new("typed", typed::checks()),
            CheckGroup::new("versions", versions::checks()),
        ];
        groups.extend(facts::groups());
        groups
    }
}

/// Every provider a run over Rust files registers: the shared checks, then the Rust ones.
#[must_use]
pub fn rust_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(RustCheckProvider),
        Box::new(taint::rust_taint_provider()),
    ]
}
