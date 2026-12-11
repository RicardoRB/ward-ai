//! Builds the Kotlin checks of the `scope` family from their rule bodies: the checks that read the
//! scopes of a unit, name shadowing included.
use crate::domain::checks::kotlin::scope::{ScopeCheck, ScopeRule};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

fn build(rule: ScopeRule, body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let check = ScopeCheck::new(rule, body.required("message")?);
    Ok(BuiltCheck::Unit(Box::new(check)))
}

/// The checks of this family, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        (
            "kotlin-unused-parameter".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::UnusedParameter, body)),
        ),
        (
            "kotlin-unused-private-member".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::UnusedPrivateMember, body)),
        ),
        (
            "kotlin-unused-private-class".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::UnusedPrivateClass, body)),
        ),
        (
            "kotlin-unused-private-property".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::UnusedPrivateProperty, body)),
        ),
        (
            "kotlin-var-could-be-val".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::VarCouldBeVal, body)),
        ),
        (
            "kotlin-nested-classes-visibility".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::NestedClassesVisibility, body)),
        ),
        (
            "kotlin-name-shadowing".to_owned(),
            CheckFactory::new(|body| build(ScopeRule::NameShadowing, body)),
        ),
    ])
}
