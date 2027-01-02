//! The declarative checks that only TypeScript and JavaScript rules use, and the providers a run
//! over those files registers. Each family of checks is a group: its module
//! names its checks, and the provider only joins the groups.
mod angular;
mod aria;
mod eslint;
mod exempted;
mod flow;
mod layout;
mod lint;
mod literals;
mod project;
mod restricted;
mod scoped;
mod smells;
mod statements;
mod style;
mod symbols;
mod typescript_members;
mod vue;
pub mod taint;

use crate::domain::checks::smells::commented_out_code::ParseFragment;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckGroup, CheckProvider, CoreCheckProvider, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?)))))
}

/// The checks of the Node module; each family is a group of [`NodeCheckProvider`].
#[derive(Debug, Clone, Copy)]
pub struct NodeCheckProvider {
    parse: ParseFragment,
}

impl NodeCheckProvider {
    /// The provider; `parse` reads the code of a comment for the commented-out-code check.
    #[must_use]
    pub const fn new(parse: ParseFragment) -> Self {
        Self { parse }
    }
}

impl CheckProvider for NodeCheckProvider {
    fn name(&self) -> &str {
        "node"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        vec![
            CheckGroup::new("angular", angular::checks()),
            CheckGroup::new("aria", aria::checks()),
            CheckGroup::new("lint", lint::checks()),
            CheckGroup::new("statements", statements::checks()),
            CheckGroup::new("eslint", eslint::checks()),
            CheckGroup::new("flow", flow::checks()),
            CheckGroup::new("project", project::checks()),
            CheckGroup::new("restricted", restricted::checks()),
            CheckGroup::new("literals", literals::checks()),
            CheckGroup::new("scoped", scoped::checks()),
            CheckGroup::new("smells", smells::checks(self.parse)),
            CheckGroup::new("style", style::checks()),
            CheckGroup::new("symbols", symbols::checks()),
            CheckGroup::new("layout", layout::checks()),
            CheckGroup::new("typescript_members", typescript_members::checks()),
            CheckGroup::new("vue", vue::checks()),
            CheckGroup::new("exempted", exempted::checks()),
        ]
    }
}

/// Every provider a run over TypeScript and JavaScript files registers: the shared checks, then
/// the Node ones.
#[must_use]
pub fn node_providers(parse: ParseFragment) -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(NodeCheckProvider::new(parse))]
}
