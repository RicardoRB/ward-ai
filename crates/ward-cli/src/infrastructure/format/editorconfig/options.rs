//! Maps the options a formatter declares to the EditorConfig keys that feed them. The shared
//! options map to standard keys, language options to `ward_` keys.

use super::layout::{
    INDENT_SIZE, INDENT_STYLE, INDENT_STYLE_OPTION, INDENT_WIDTH_OPTION, LINE_WIDTH_OPTION, MAX_BLANK_LINES_OPTION,
    MAX_LINE_LENGTH, TAB_WIDTH,
};
use super::settings::{WARD_MAX_BLANK_LINES, WARD_PREFIX};
use super::values::Effective;
use ward_analysis_api::domain::format::{FormatOption, FormatOptionType};

pub(super) fn is_shared(option_key: &str) -> bool {
    matches!(option_key, LINE_WIDTH_OPTION | INDENT_STYLE_OPTION | INDENT_WIDTH_OPTION | MAX_BLANK_LINES_OPTION)
}

/// The EditorConfig key that feeds an option; `indent-width` reads `tab_width` when
/// `indent_size = tab`.
pub(super) fn source_key(option_key: &str, effective: &Effective) -> String {
    match option_key {
        LINE_WIDTH_OPTION => MAX_LINE_LENGTH.to_owned(),
        INDENT_STYLE_OPTION => INDENT_STYLE.to_owned(),
        INDENT_WIDTH_OPTION if uses_tab_width(effective) => TAB_WIDTH.to_owned(),
        INDENT_WIDTH_OPTION => INDENT_SIZE.to_owned(),
        MAX_BLANK_LINES_OPTION => WARD_MAX_BLANK_LINES.to_owned(),
        other => format!("{WARD_PREFIX}{}", other.replace('-', "_")),
    }
}

/// The value the formatter receives: `off` for the line width is unbounded.
pub(super) fn option_value(option: &FormatOption, value: &str) -> String {
    if option.key() == LINE_WIDTH_OPTION && value == "off" {
        i32::MAX.to_string()
    } else {
        value.to_owned()
    }
}

/// The values an option accepts, for an error message.
pub(super) fn option_reason(option: &FormatOption) -> String {
    if option.allowed_values().is_empty() {
        let name = match option.option_type() {
            FormatOptionType::Integer => "integer",
            FormatOptionType::Boolean => "boolean",
            FormatOptionType::Text => "text",
        };
        return format!("expected a {name} value");
    }
    format!("supported values are {}", option.allowed_values().join(", "))
}

fn uses_tab_width(effective: &Effective) -> bool {
    effective.get(INDENT_SIZE).is_some_and(|setting| setting.value == "tab")
}
