//! The factories of the TypeScript lint checks, ports of typescript-eslint rules: the syntax
//! checks without options, those whose options change what they report, and the typed ones.

mod syntax;
mod typed;

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| {
        Ok(BuiltCheck::Unit(Box::new(build(body.required("message")?))))
    })
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut checks = syntax::checks();
    checks.extend(typed::checks());
    checks
}
