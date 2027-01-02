//! The factories of the checks on declarations and the comments around them.
use super::typed::{Plain, built, plain};
use crate::domain::checks::declarations::declaration_rules as rules;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{CheckFactory, RuleBody};

const PLAIN: [Plain; 6] = [
    ("return-from-void", rules::return_from_void),
    ("suppress-warnings-without-explanation", rules::suppress_warnings_without_explanation),
    ("type-name-shadowing", rules::type_name_shadowing),
    ("lock-on-non-enclosing-class-literal", rules::lock_on_non_enclosing_class_literal),
    ("finally-break-continue", rules::finally_jump),
    ("inline-format-string", rules::inline_format_string),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut checks: BTreeMap<_, _> = PLAIN.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    checks.insert(
        "incorrect-main-method".to_owned(),
        CheckFactory::new(|body: &RuleBody| built(body, rules::incorrect_main_method(body.integer("java-release")?))),
    );
    checks
}
