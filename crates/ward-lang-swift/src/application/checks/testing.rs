//! The checks on tests.
use super::factories::finder;
use crate::domain::checks::quick;
use crate::domain::checks::xct_matchers;
use ward_analysis_engine::application::rule::CheckFactory;

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-quick-discouraged-call".to_owned(), finder(quick::quick_discouraged_call)),
        ("swift-empty-xctest-method".to_owned(), finder(quick::empty_test_method)),
        ("swift-quick-discouraged-focused-test".to_owned(), finder(quick::quick_focused_test)),
        ("swift-xct-specific-matcher".to_owned(), finder(xct_matchers::specific_matcher)),
    ]
}
