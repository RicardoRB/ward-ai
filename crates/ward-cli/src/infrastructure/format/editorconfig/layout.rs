//! The standard EditorConfig keys that Ward reads around the formatter: line ending, final
//! newline and byte order mark. The width and indent keys are checked here, in the order of the
//! jar, and reach the formatter as options.

use super::values::{Effective, Setting, flag, number_or, whole};
use crate::domain::config::WardError;
use crate::domain::format::{ByteOrderMark, FormatLayout, LineEnding};
use ward_analysis_api::domain::format::FormatOptions;

pub(super) const LINE_WIDTH_OPTION: &str = "line-width";
pub(super) const INDENT_STYLE_OPTION: &str = "indent-style";
pub(super) const INDENT_WIDTH_OPTION: &str = "indent-width";
pub(super) const MAX_BLANK_LINES_OPTION: &str = "max-blank-lines";

pub(super) const INDENT_STYLE: &str = "indent_style";
pub(super) const INDENT_SIZE: &str = "indent_size";
pub(super) const TAB_WIDTH: &str = "tab_width";
pub(super) const END_OF_LINE: &str = "end_of_line";
pub(super) const INSERT_FINAL_NEWLINE: &str = "insert_final_newline";
pub(super) const MAX_LINE_LENGTH: &str = "max_line_length";
pub(super) const CHARSET: &str = "charset";

/// The standard keys Ward reads.
pub(super) const KEYS: [&str; 7] =
    [INDENT_STYLE, INDENT_SIZE, TAB_WIDTH, END_OF_LINE, INSERT_FINAL_NEWLINE, MAX_LINE_LENGTH, CHARSET];

const FALLBACK_INDENT_WIDTH: i32 = 4;
const FALLBACK_MAX_BLANK_LINES: i32 = 1;
const MINIMUM: i32 = 1;

/// The layout of one file from its merged values; a wrong value is an error.
pub(super) fn layout(effective: &Effective, defaults: &FormatOptions) -> Result<FormatLayout, WardError> {
    check_indent(effective, defaults)?;
    check_max_line_length(effective)?;
    check_indent_style(effective)?;
    Ok(FormatLayout {
        line_ending: line_ending(effective.get(END_OF_LINE))?,
        insert_final_newline: flag(effective, INSERT_FINAL_NEWLINE, true)?,
        byte_order_mark: byte_order_mark(effective.get(CHARSET))?,
    })
}

/// A declared whole-number default, or the fallback when the formatter does not declare it.
pub(super) fn declared_int(defaults: &FormatOptions, key: &str, fallback: i32) -> i32 {
    defaults.integer(key).unwrap_or(fallback)
}

pub(super) fn default_max_blank_lines(defaults: &FormatOptions) -> i32 {
    declared_int(defaults, MAX_BLANK_LINES_OPTION, FALLBACK_MAX_BLANK_LINES)
}

fn check_indent(effective: &Effective, defaults: &FormatOptions) -> Result<(), WardError> {
    let indent = effective.get(INDENT_SIZE);
    let numeric = match indent {
        Some(setting) if setting.value != "tab" => whole(setting, INDENT_SIZE, MINIMUM)?,
        _ => declared_int(defaults, INDENT_WIDTH_OPTION, FALLBACK_INDENT_WIDTH),
    };
    number_or(effective, TAB_WIDTH, MINIMUM, numeric).map(|_| ())
}

fn check_max_line_length(effective: &Effective) -> Result<(), WardError> {
    match effective.get(MAX_LINE_LENGTH) {
        Some(setting) if setting.value != "off" => whole(setting, MAX_LINE_LENGTH, MINIMUM).map(|_| ()),
        _ => Ok(()),
    }
}

fn check_indent_style(effective: &Effective) -> Result<(), WardError> {
    match effective.get(INDENT_STYLE) {
        Some(setting) if !matches!(setting.value.as_str(), "space" | "tab") => {
            Err(setting.invalid(INDENT_STYLE, "supported values are space, tab"))
        }
        _ => Ok(()),
    }
}

fn line_ending(setting: Option<&Setting>) -> Result<Option<LineEnding>, WardError> {
    match setting {
        None => Ok(None),
        Some(s) => match s.value.as_str() {
            "lf" => Ok(Some(LineEnding::Lf)),
            "crlf" => Ok(Some(LineEnding::Crlf)),
            _ => Err(s.invalid(END_OF_LINE, "supported values are lf, crlf")),
        },
    }
}

fn byte_order_mark(setting: Option<&Setting>) -> Result<ByteOrderMark, WardError> {
    match setting {
        None => Ok(ByteOrderMark::Preserve),
        Some(s) => match s.value.as_str() {
            "utf-8-bom" => Ok(ByteOrderMark::Required),
            "utf-8" => Ok(ByteOrderMark::Preserve),
            _ => Err(s.invalid(CHARSET, "supported values are utf-8, utf-8-bom")),
        },
    }
}
