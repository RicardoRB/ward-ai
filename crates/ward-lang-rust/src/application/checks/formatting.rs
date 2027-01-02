//! The checks on spacing and format strings.
use super::factories::{lint};
use crate::domain::lints::{array_commas, format_args, format_literals, macro_commas, spacing};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-named-arguments-used-positionally".to_owned(), lint(format_args::named_arguments_used_positionally)),
        ("rust-literal-string-with-formatting-args".to_owned(), lint(format_literals::literal_string_with_formatting_args)),
        ("rust-possible-missing-else".to_owned(), lint(spacing::possible_missing_else)),
        ("rust-suspicious-else-formatting".to_owned(), lint(spacing::suspicious_else_formatting)),
        ("rust-suspicious-assignment-formatting".to_owned(), lint(spacing::suspicious_assignment_formatting)),
        ("rust-suspicious-unary-op-formatting".to_owned(), lint(spacing::suspicious_unary_op_formatting)),
        ("rust-unnecessary-trailing-comma".to_owned(), lint(macro_commas::unnecessary_trailing_comma)),
        ("rust-possible-missing-comma".to_owned(), lint(array_commas::possible_missing_comma)),
    ]
}
