//! Turns the lexer's tokens and the comments between them into entries in source order. The lexer
//! skips comments, so they are found in the text between two tokens; a comment never sits inside a
//! token, because strings and numbers are tokens.

use super::java_text::{is_blank, strip_trailing};
use super::tokens::TokenLeaf;

const COMMENT_START: u16 = b'#' as u16;
const LINE_BREAK: u16 = b'\n' as u16;
const NEWLINE_TEXT: &str = "\n";
const COMMENT_TYPE: &str = "comment";

/// What a Python source entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A token of the default channel.
    Token,
    /// A comment, which the lexer skips.
    Comment,
    /// The end of a logical line.
    Newline,
    /// The start of an indented block.
    Indent,
    /// The end of an indented block.
    Dedent,
}

/// One entry of a Python source in source order.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub(super) kind: Kind,
    /// The lexer token type name; unused for comments and structural markers.
    pub(super) token_type: String,
    /// The text as written; a comment loses its trailing spaces, a marker has a fixed text.
    pub(super) text: String,
    /// The index of the first character, or -1 for a structural marker.
    pub(super) start: i64,
    /// The index of the last character, or -1 for a structural marker.
    pub(super) stop: i64,
    pub(super) line: usize,
    /// The column where the entry starts, from 0.
    pub(super) column: usize,
    /// Whether only spaces precede the entry on its line.
    pub(super) own_line: bool,
}

impl Entry {
    /// The type name the safety checks compare.
    pub(super) fn type_name(&self) -> &str {
        match self.kind {
            Kind::Comment => COMMENT_TYPE,
            Kind::Token => &self.token_type,
            Kind::Newline => "NEWLINE",
            Kind::Indent => "INDENT",
            Kind::Dedent => "DEDENT",
        }
    }

    /// The last line the entry touches.
    pub(super) fn end_line(&self) -> usize {
        self.line + self.text.matches('\n').count()
    }

    /// Whether the entry is a line break the safety checks leave out at the end of a source.
    pub(super) fn is_line_break(&self) -> bool {
        self.kind == Kind::Newline && self.text == NEWLINE_TEXT
    }
}

/// The source as UTF-16 units, which the token positions index, and the entries made so far.
struct Builder<'a> {
    units: &'a [u16],
    line_starts: Vec<usize>,
    entries: Vec<Entry>,
    scanned: usize,
}

/// Builds the entries of a source from its tokens.
pub(super) fn of(units: &[u16], tokens: &[TokenLeaf]) -> Vec<Entry> {
    let mut builder = Builder {
        units,
        line_starts: line_starts(units),
        entries: Vec::new(),
        scanned: 0,
    };
    for token in tokens {
        builder.add(token);
    }
    builder.scan_comments(units.len());
    builder.entries
}

fn line_starts(units: &[u16]) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            units
                .iter()
                .enumerate()
                .filter(|(_, unit)| **unit == LINE_BREAK)
                .map(|(index, _)| index + 1),
        )
        .collect()
}

fn signed(index: usize) -> i64 {
    i64::try_from(index).unwrap_or(i64::MAX)
}

fn marker(kind: Kind, text: &str, line: usize) -> Entry {
    Entry {
        kind,
        token_type: String::new(),
        text: text.to_owned(),
        start: -1,
        stop: -1,
        line,
        column: 0,
        own_line: false,
    }
}

impl Builder<'_> {
    fn add(&mut self, token: &TokenLeaf) {
        self.scan_comments(token.start);
        let entry = match token.kind.as_str() {
            "NEWLINE" => marker(Kind::Newline, NEWLINE_TEXT, token.line),
            "INDENT" => marker(Kind::Indent, "", token.line),
            "DEDENT" => marker(Kind::Dedent, "", token.line),
            _ => {
                self.scanned = token.end;
                Entry {
                    kind: Kind::Token,
                    token_type: token.kind.clone(),
                    text: token.text.clone(),
                    start: signed(token.start),
                    stop: signed(token.end) - 1,
                    line: token.line,
                    column: token.column,
                    own_line: false,
                }
            }
        };
        self.entries.push(entry);
    }

    /// Adds the comments that start before `to`, and moves the scan past them.
    fn scan_comments(&mut self, to: usize) {
        let end = to.min(self.units.len());
        let mut index = self.scanned;
        while index < end {
            index = if self.units[index] == COMMENT_START {
                self.add_comment(index)
            } else {
                index + 1
            };
        }
        self.scanned = self.scanned.max(index.max(end));
    }

    fn add_comment(&mut self, at: usize) -> usize {
        let line_end = self.units[at..]
            .iter()
            .position(|unit| *unit == LINE_BREAK)
            .map_or(self.units.len(), |found| at + found);
        let line_start = self.units[..at]
            .iter()
            .rposition(|unit| *unit == LINE_BREAK)
            .map_or(0, |found| found + 1);
        let own = is_blank(&String::from_utf16_lossy(&self.units[line_start..at]));
        let full = String::from_utf16_lossy(&self.units[at..line_end]);
        self.entries.push(Entry {
            kind: Kind::Comment,
            token_type: String::new(),
            text: strip_trailing(&full).to_owned(),
            start: signed(at),
            stop: signed(line_end) - 1,
            line: self.line_of(at),
            column: at - line_start,
            own_line: own,
        });
        line_end
    }

    fn line_of(&self, position: usize) -> usize {
        self.line_starts.partition_point(|start| *start <= position)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tokens::shape;
    use super::*;

    fn entries_of(source: &str) -> Vec<Entry> {
        let units: Vec<u16> = source.encode_utf16().collect();
        of(&units, &shape(source).unwrap().tokens)
    }

    #[test]
    fn comments_are_found_between_tokens_with_their_place() {
        let entries = entries_of("x = 1  # one \n# own\ny = 2\n");
        let comments: Vec<&Entry> = entries.iter().filter(|e| e.kind == Kind::Comment).collect();
        assert_eq!(comments.len(), 2);
        assert_eq!(
            (comments[0].text.as_str(), comments[0].own_line),
            ("# one", false)
        );
        assert_eq!((comments[0].line, comments[0].column), (1, 7));
        assert_eq!(
            (comments[1].text.as_str(), comments[1].own_line),
            ("# own", true)
        );
        assert_eq!(comments[1].line, 2);
    }

    #[test]
    fn markers_and_tokens_carry_their_type_names() {
        let entries = entries_of("if x:\n    y\n");
        let names: Vec<&str> = entries.iter().map(Entry::type_name).collect();
        assert_eq!(
            names,
            [
                "'if'", "NAME", "':'", "NEWLINE", "INDENT", "NAME", "NEWLINE", "DEDENT"
            ]
        );
        assert!(entries[3].is_line_break() && !entries[0].is_line_break());
    }

    #[test]
    fn a_string_with_a_line_break_ends_on_a_later_line() {
        let entries = entries_of("x = '''a\nb'''\n");
        let string = entries.iter().find(|e| e.token_type == "STRING").unwrap();
        assert_eq!((string.line, string.end_line()), (1, 2));
    }

    #[test]
    fn a_comment_after_an_astral_character_reads_the_shifted_window_as_java_does() {
        let entries = entries_of("s = '\u{1f600}'  # c\n");
        assert!(entries.iter().any(|e| e.kind == Kind::Comment));
    }
}
