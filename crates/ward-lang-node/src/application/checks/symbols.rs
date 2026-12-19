//! The factories of the checks that follow a name to what it binds.

use crate::domain::checks::scoped::support::Scoped;
use crate::domain::checks::symbols::atomic::AtomicUpdateCheck;
use crate::domain::checks::symbols::hooks::ExhaustiveDependenciesCheck;
use crate::domain::checks::symbols::qualifier::UnnecessaryQualifierCheck;
use crate::domain::checks::symbols::qwik::{HookUsageCheck, LoaderLocationCheck, SerializableScopeCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

const MESSAGE: &str = "message";

/// A factory of a check whose only parameter is its message.
fn message_only<C: RuleCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(build(body.required(MESSAGE)?)))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("node-unnecessary-qualifier".to_owned(), message_only(UnnecessaryQualifierCheck::new)),
        (
            "node-atomic-updates".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(Scoped(AtomicUpdateCheck::new(body.required("message")?)))))
            }),
        ),
        ("node-qwik-method-usage".to_owned(), message_only(HookUsageCheck::new)),
        (
            "node-qwik-loader-location".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(LoaderLocationCheck::new(
                    body.required("location-message")?,
                    body.required("export-message")?,
                    body.required("name-message")?,
                ))))
            }),
        ),
        (
            "node-qwik-lexical-scope".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(SerializableScopeCheck::new(
                    body.required("message")?,
                    body.required("handler-message")?,
                ))))
            }),
        ),
        (
            "node-exhaustive-dependencies".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(Scoped(ExhaustiveDependenciesCheck::new(
                    body.required("message")?,
                    body.required("unnecessary-message")?,
                    body.required("array-message")?,
                )))))
            }),
        ),
    ])
}
