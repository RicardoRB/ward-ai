//! The factories of the checks that follow a name to what it binds.

use super::message_only;
use crate::domain::checks::scoped::support::{Scoped, ViewedCheck};
use crate::domain::checks::symbols::array_sort::ArraySortCompareCheck;
use crate::domain::checks::symbols::atomic::AtomicUpdateCheck;
use crate::domain::checks::symbols::catch_variable::UnknownCatchVariableCheck;
use crate::domain::checks::symbols::effects::{AsyncEffectCheck, EffectCleanupCheck};
use crate::domain::checks::symbols::hooks::ExhaustiveDependenciesCheck;
use crate::domain::checks::symbols::keys::RandomKeyCheck;
use crate::domain::checks::symbols::new_cap::NewCapCheck;
use crate::domain::checks::symbols::props::ComponentPropsCheck;
use crate::domain::checks::symbols::qualifier::UnnecessaryQualifierCheck;
use crate::domain::checks::symbols::render::{MutatedStateCheck, SetStateInRenderCheck};
use crate::domain::checks::symbols::qwik::{HookUsageCheck, LoaderLocationCheck, SerializableScopeCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

/// A factory of a check that reads the scopes and whose only parameter is its message.
fn scoped_message<C: ViewedCheck + 'static>(build: fn(String) -> C) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(Scoped(build(body.required("message")?))))))
}

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "node-array-sort-compare".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(ArraySortCompareCheck(body.required("message")?))))
            }),
        ),
        (
            "node-unknown-catch-variable".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                let check = UnknownCatchVariableCheck::new(body.required("message")?).map_err(BodyError::Invalid)?;
                Ok(BuiltCheck::Unit(Box::new(check)))
            }),
        ),
        (
            "node-new-cap".to_owned(),
            CheckFactory::new(|body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(NewCapCheck(body.required("message")?))))),
        ),
        ("node-unnecessary-qualifier".to_owned(), message_only(UnnecessaryQualifierCheck::new)),
        (
            "node-atomic-updates".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(Scoped(AtomicUpdateCheck::new(body.required("message")?)))))
            }),
        ),
        ("node-qwik-method-usage".to_owned(), message_only(HookUsageCheck::new)),
        ("node-react-async-effect".to_owned(), message_only(AsyncEffectCheck)),
        ("node-react-effect-cleanup".to_owned(), message_only(EffectCleanupCheck)),
        ("node-react-random-key".to_owned(), message_only(RandomKeyCheck)),
        ("node-react-state-set-in-render".to_owned(), scoped_message(SetStateInRenderCheck)),
        ("node-react-state-mutation".to_owned(), scoped_message(MutatedStateCheck)),
        (
            "node-react-component-props".to_owned(),
            CheckFactory::new(|body: &RuleBody| {
                Ok(BuiltCheck::Unit(Box::new(ComponentPropsCheck::new(body.integer_or("max", 10)?, body.required("message")?))))
            }),
        ),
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
