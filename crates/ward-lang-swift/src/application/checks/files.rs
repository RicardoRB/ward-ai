//! The checks on whole files: names, order, line ends and contents.
use super::factories::{finder, unit_finder, unit_value_finder, value_finder};
use crate::domain::checks::contents;
use crate::domain::checks::file_types;
use crate::domain::checks::files;
use crate::domain::checks::sources;
use ward_analysis_engine::application::rule::CheckFactory;

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("swift-one-declaration-per-file".to_owned(), finder(files::one_declaration_per_file)),
        ("swift-single-test-class".to_owned(), finder(files::single_test_class)),
        ("swift-conditional-returns-on-newline".to_owned(), finder(files::conditional_returns_on_newline)),
        ("swift-no-grouping-extension".to_owned(), finder(files::no_grouping_extension)),
        ("swift-multiline-call-arguments".to_owned(), finder(files::multiline_call_arguments)),
        ("swift-convenience-type".to_owned(), finder(files::convenience_type)),
        ("swift-operator-usage-whitespace".to_owned(), finder(files::operator_usage_whitespace)),
        ("swift-array-trailing-comma".to_owned(), finder(sources::array_trailing_comma)),
        ("swift-vertical-parameter-alignment-on-call".to_owned(), finder(files::vertical_parameter_alignment_on_call)),
        ("swift-file-types-order".to_owned(), unit_finder(file_types::file_types_order)),
        ("swift-newline-at-end-of-file".to_owned(), unit_finder(sources::newline_at_end_of_file)),
        ("swift-line-ending".to_owned(), unit_finder(sources::line_ending)),
        ("swift-file-name-no-space".to_owned(), unit_finder(sources::file_name_no_space)),
        ("swift-file-name".to_owned(), unit_value_finder("{value}", sources::file_name)),
        ("swift-type-contents-order".to_owned(), value_finder("{kind}", contents::type_contents_order)),
    ]
}
