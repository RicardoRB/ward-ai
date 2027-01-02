//! The factories of the security checks.
use super::factories::{Plain, plain_table};
use crate::domain::checks::finder_checks::TypedCheck;
use crate::domain::checks::security::{cookies, security_checks, unsafe_class};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 2] = [
    ("overridable-security-check", security_checks::overridable_security_check),
    ("unsafe-class-use", unsafe_class::unsafe_class_use),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("unsecured-cookie".to_owned(), CheckFactory::new(unsecured_cookie)),
    ])
}

fn unsecured_cookie(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = cookies::unsecured_cookie(body.strings("declaring-types")?);
    let check = TypedCheck::new(body.required("message")?, cookies::cookie_need(), find);
    Ok(BuiltCheck::Unit(Box::new(check)))
}
