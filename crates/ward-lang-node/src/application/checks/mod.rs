//! The declarative checks that only TypeScript and JavaScript rules use, and the providers a run
//! over those files registers. Each family of checks has its own module and map.
mod angular;
mod aria;
mod eslint;
mod flow;
mod layout;
mod lint;
mod literals;
mod project;
mod restricted;
mod scoped;
mod statements;
mod style;
mod symbols;
mod typescript_members;
mod vue;
pub mod taint;

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?)))))
}

/// The checks of the Node module; each family adds its map to [`NodeCheckProvider::checks`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NodeCheckProvider;

impl CheckProvider for NodeCheckProvider {
    fn name(&self) -> &str {
        "node"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let mut all = BTreeMap::new();
        all.extend(angular::checks());
        all.extend(aria::checks());
        all.extend(lint::checks());
        all.extend(statements::checks());
        all.extend(eslint::checks());
        all.extend(flow::checks());
        all.extend(project::checks());
        all.extend(restricted::checks());
        all.extend(literals::checks());
        all.extend(scoped::checks());
        all.extend(style::checks());
        all.extend(symbols::checks());
        all.extend(layout::checks());
        all.extend(typescript_members::checks());
        all.extend(vue::checks());
        all
    }
}

/// Every provider a run over TypeScript and JavaScript files registers: the shared checks, then
/// the Node ones.
#[must_use]
pub fn node_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(NodeCheckProvider)]
}
