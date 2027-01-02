//! The checks on security.
use super::factories::finder;
use crate::domain::checks::secured;
use ward_analysis_engine::application::rule::CheckFactory;

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-cookie-missing-secure".to_owned(), finder(secured::cookie_missing_secure)),
        ("swift-untrusted-deserialization".to_owned(), finder(secured::untrusted_deserialization)),
        ("swift-tls-verification-disabled".to_owned(), finder(secured::unverified_tls)),
    ]
}
