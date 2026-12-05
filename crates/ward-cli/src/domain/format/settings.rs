//! The settings of one file: whether it is formatted, the layout around the formatter, and the
//! options of the formatter itself.

use ward_analysis_api::domain::format::FormatOptions;

/// The line ending a file is written with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    Crlf,
}

/// Whether a file gets a byte order mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteOrderMark {
    /// Keep what the file has.
    Preserve,
    /// Write one.
    Required,
}

/// What `.editorconfig` says about a file beyond the formatter's own options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatLayout {
    /// The line ending to write; the file's own when none.
    pub line_ending: Option<LineEnding>,
    pub insert_final_newline: bool,
    pub byte_order_mark: ByteOrderMark,
}

/// The settings of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatSettings {
    /// Whether the file is formatted at all (`ward_format`).
    pub enabled: bool,
    pub layout: FormatLayout,
    pub options: FormatOptions,
}
