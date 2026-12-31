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
mod smells;
mod statements;
mod style;
mod symbols;
mod typescript_members;
mod vue;
pub mod taint;

use crate::domain::checks::documented::{Documented, DocumentedCheck};
use crate::domain::checks::pattern_keys::OutsidePatternKeysCheck;
use crate::domain::checks::smells::commented_out_code::ParseFragment;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody, forbidden_node, node_filter};
use ward_analysis_engine::domain::check::{CountCheck, ModifierTable, RuleCheck};

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?)))))
}

/// `forbidden-node` without the property names that destructuring patterns read.
fn id_length(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let shapes = forbidden_node(body, ModifierTable::none())?;
    Ok(BuiltCheck::Unit(Box::new(OutsidePatternKeysCheck::new(shapes))))
}

/// `forbidden-node` without the findings at a documented form.
fn documented(form: Documented) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        let shapes = forbidden_node(body, ModifierTable::none())?;
        Ok(BuiltCheck::Unit(Box::new(DocumentedCheck::new(shapes, form))))
    })
}

/// `count`, without the declarations of a loop head.
fn declaration_count(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let count = CountCheck::new(
        node_filter(body, ModifierTable::none())?,
        body.strings("counted")?,
        body.optional_strings("skip")?,
        body.integer("max")?,
        body.required("message")?,
    );
    Ok(BuiltCheck::Unit(Box::new(DocumentedCheck::new(count, Documented::LoopHead))))
}

/// The checks of the Node module; each family adds its map to [`NodeCheckProvider::checks`].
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
        all.extend(smells::checks(self.parse));
        all.extend(style::checks());
        all.extend(symbols::checks());
        all.extend(layout::checks());
        all.extend(typescript_members::checks());
        all.extend(vue::checks());
        all.insert("node-id-length".to_owned(), CheckFactory::new(id_length));
        all.insert("node-runtime-module".to_owned(), documented(Documented::TypeOnlyModule));
        all.insert("node-untyped-return".to_owned(), documented(Documented::TypedReturn));
        all.insert("node-declaration-count".to_owned(), CheckFactory::new(declaration_count));
        all.insert("node-inherited-name".to_owned(), documented(Documented::Override));
        all.insert("node-empty-interface".to_owned(), documented(Documented::ExportedInterface));
        all
    }
}

/// Every provider a run over TypeScript and JavaScript files registers: the shared checks, then
/// the Node ones.
#[must_use]
pub fn node_providers(parse: ParseFragment) -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(NodeCheckProvider::new(parse))]
}
