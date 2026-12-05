//! Applies the layout settings to a formatted text and compares texts for the first line that
//! differs.

use super::settings::{ByteOrderMark, FormatLayout, LineEnding};

/// `formatted` (with `\n` line endings) with the final newline and the line ending of `layout`;
/// `original` is the line ending of the file, used when the layout names none.
pub fn apply(formatted: &str, layout: &FormatLayout, original: LineEnding) -> String {
    let body = final_newline(formatted, layout.insert_final_newline);
    match layout.line_ending.unwrap_or(original) {
        LineEnding::Crlf => body.replace('\n', "\r\n"),
        LineEnding::Lf => body,
    }
}

/// Whether the written file has a byte order mark.
pub fn byte_order_mark(layout: &FormatLayout, original: bool) -> bool {
    layout.byte_order_mark == ByteOrderMark::Required || original
}

/// The line ending of a text: CRLF when its first line break is one.
pub fn line_ending_of(text: &str) -> LineEnding {
    match text.find('\n') {
        Some(at) if at > 0 && text.as_bytes()[at - 1] == b'\r' => LineEnding::Crlf,
        _ => LineEnding::Lf,
    }
}

/// The first line, from one, where two texts differ, whatever their line endings.
pub fn first_different_line(before: &str, after: &str) -> usize {
    let first = before.replace("\r\n", "\n");
    let second = after.replace("\r\n", "\n");
    let (first, second): (Vec<&str>, Vec<&str>) = (first.split('\n').collect(), second.split('\n').collect());
    let shared = first.len().min(second.len());
    (0..shared).find(|&i| first[i] != second[i]).map_or(shared + 1, |i| i + 1)
}

fn final_newline(text: &str, insert: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    match (insert, text.strip_suffix('\n')) {
        (true, None) => format!("{text}\n"),
        (false, Some(without)) => without.to_owned(),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: FormatLayout = FormatLayout {
        line_ending: None,
        insert_final_newline: true,
        byte_order_mark: ByteOrderMark::Preserve,
    };

    #[test]
    fn the_final_newline_is_inserted_or_removed_and_an_empty_text_stays_empty() {
        assert_eq!(apply("a", &LAYOUT, LineEnding::Lf), "a\n");
        assert_eq!(apply("a\n", &LAYOUT, LineEnding::Lf), "a\n");
        assert_eq!(apply("", &LAYOUT, LineEnding::Lf), "");
        let without = FormatLayout { insert_final_newline: false, ..LAYOUT };
        assert_eq!(apply("a\n", &without, LineEnding::Lf), "a");
        assert_eq!(apply("a", &without, LineEnding::Lf), "a");
    }

    #[test]
    fn the_line_ending_is_the_layouts_or_else_the_files() {
        assert_eq!(apply("a\nb\n", &LAYOUT, LineEnding::Crlf), "a\r\nb\r\n");
        let lf = FormatLayout { line_ending: Some(LineEnding::Lf), ..LAYOUT };
        assert_eq!(apply("a\nb\n", &lf, LineEnding::Crlf), "a\nb\n");
        let crlf = FormatLayout { line_ending: Some(LineEnding::Crlf), ..LAYOUT };
        assert_eq!(apply("a\n", &crlf, LineEnding::Lf), "a\r\n");
    }

    #[test]
    fn the_line_ending_of_a_text_is_that_of_its_first_break() {
        assert_eq!(line_ending_of("a\r\nb\n"), LineEnding::Crlf);
        assert_eq!(line_ending_of("a\nb\r\n"), LineEnding::Lf);
        assert_eq!(line_ending_of("\nb"), LineEnding::Lf);
        assert_eq!(line_ending_of("ab"), LineEnding::Lf);
    }

    #[test]
    fn a_byte_order_mark_is_kept_or_required() {
        assert!(!byte_order_mark(&LAYOUT, false) && byte_order_mark(&LAYOUT, true));
        let required = FormatLayout { byte_order_mark: ByteOrderMark::Required, ..LAYOUT };
        assert!(byte_order_mark(&required, false));
    }

    #[test]
    fn the_first_different_line_ignores_line_endings() {
        assert_eq!(first_different_line("a\r\nb\r\n", "a\nb\n"), 3);
        assert_eq!(first_different_line("a\nb\n", "a\nc\n"), 2);
        assert_eq!(first_different_line("a", "a\nb"), 2);
        assert_eq!(first_different_line("x", "y"), 1);
    }
}
