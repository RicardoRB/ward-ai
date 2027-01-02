//! The factories of the strings checks.
use super::factories::{Plain, built, plain_table, typed_finder};
use crate::domain::checks::calls::dropped_result_set;
use crate::domain::checks::finder_checks::{TypedCheck, TypedHitCheck};
use crate::domain::checks::strings::{
    concatenation_in_append, consecutive_appends, duplicated_constants, hard_coded_paths,
    inverted_length_guard, literal_argument, log_guards, own_case_conversions, regex_literals,
    string_instantiation, string_range,
};
use crate::domain::checks::strings::literal_argument::Mode as LiteralMode;
use crate::domain::checks::strings::string_buffer_capacity::insufficient_string_buffer;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{BodyError, BuiltCheck, CheckFactory, RuleBody};

const PLAIN: [Plain; 6] = [
    ("hard-coded-sd-card-path", hard_coded_paths::hard_coded_sd_card_path),
    ("insufficient-string-buffer-declaration", insufficient_string_buffer),
    ("case-without-locale", own_case_conversions::case_without_locale),
    ("consecutive-appends-should-reuse", consecutive_appends::consecutive_appends),
    ("deduplicate-constants", duplicated_constants::deduplicate_constants),
    ("inverted-length-guard", inverted_length_guard::inverted_length_guard),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = plain_table(&PLAIN);
    all.extend(with_factories());
    all
}

fn with_factories() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([
        ("invalid-literal-argument".to_owned(), CheckFactory::new(literal_argument)),
        ("concatenation-in-append".to_owned(), CheckFactory::new(concatenation)),
        (
            "invalid-regex-literal".to_owned(),
            typed_finder(
                regex_literals::invalid_regex_need,
                regex_literals::invalid_regex_literal,
            ),
        ),
        (
            "string-instantiation".to_owned(),
            typed_finder(string_instantiation::string_need, string_instantiation::string_instantiation),
        ),
        ("string-range".to_owned(), typed_finder(string_range::string_range_need, string_range::string_range)),
        ("format-string".to_owned(), CheckFactory::new(format_string)),
        (
            "guard-log-statement".to_owned(),
            typed_finder(dropped_result_set::calls_need, log_guards::guard_log_statement),
        ),
    ])
}

fn literal_argument(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let mode = LiteralMode::named(&body.required("mode")?)
        .ok_or_else(|| BodyError::Invalid("unknown literal mode".to_owned()))?;
    let find = literal_argument::literal_argument(mode, &body.required("call")?)
        .map_err(BodyError::Invalid)?;
    built(body, find)
}

fn concatenation(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = concatenation_in_append::concatenation_in_append(
        body.strings("declaring-types")?,
        body.strings("names")?,
    );
    let check = TypedCheck::new(
        body.required("message")?,
        concatenation_in_append::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}

fn format_string(body: &RuleBody) -> Result<BuiltCheck, BodyError> {
    let find = crate::domain::checks::strings::format_string::format_string(
        body.strings("declaring-types")?.into_iter().collect(),
        body.strings("names")?.into_iter().collect(),
    );
    let check = TypedHitCheck::new(
        body.required("message")?,
        crate::domain::checks::strings::format_string::need(),
        find,
    );
    Ok(BuiltCheck::Unit(Box::new(check)))
}
