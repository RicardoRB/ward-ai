//! Reads literal (`|`) and folded (`>`) block scalars.

use super::cursor::is_break;
use super::parser::Parser;
use super::source::Res;

/// A block scalar's text and the offset where its last content ends.
pub(super) struct Block {
    /// The decoded text.
    pub(super) text: String,
    /// The offset after the last character of the scalar, or of its header when empty.
    pub(super) end: usize,
}

/// Java's `String.isBlank`: no character that is not white space.
fn is_blank(text: &[char]) -> bool {
    text.iter().all(|c| is_java_whitespace(*c))
}

/// Java's `Character.isWhitespace`.
fn is_java_whitespace(c: char) -> bool {
    match c {
        '\u{a0}' | '\u{2007}' | '\u{202f}' => false,
        '\u{1c}'..='\u{1f}' => true,
        _ => c.is_whitespace(),
    }
}

impl Parser {
    /// Reads the scalar at the cursor, which is on the `|` or `>` indicator. The content must be
    /// indented deeper than `parent_indent`.
    pub(super) fn read_block_scalar(&mut self, parent_indent: isize) -> Res<Block> {
        let folded = self.peek() == '>';
        self.pos += 1;
        let mut explicit = 0;
        let mut chomp = 'c';
        while matches!(self.peek(), '+' | '-') || self.peek().is_ascii_digit() {
            match self.peek().to_digit(10) {
                Some(digit) => explicit = digit as usize,
                None => chomp = self.peek(),
            }
            self.pos += 1;
        }
        if !self.skip_to_line_end() {
            let message = "unexpected text after the block scalar header";
            return Err(self.fail(message, self.pos));
        }
        let header_end = self.pos;
        self.skip_break();
        let Some(indent) = self.content_indent(parent_indent, explicit) else {
            return Ok(Block {
                text: String::new(),
                end: header_end,
            });
        };
        let (rows, last) = self.collect_rows(indent, header_end);
        Ok(Block {
            text: chomped(&rows, folded, chomp),
            end: last,
        })
    }

    /// The indentation of the content lines, or none when there is no content.
    fn content_indent(&self, parent_indent: isize, explicit: usize) -> Option<usize> {
        if explicit > 0 {
            return Some(parent_indent.max(0) as usize + explicit);
        }
        let mut offset = self.pos;
        while offset < self.src.chars.len() {
            let mut index = offset;
            while self.char_at(index) == ' ' {
                index += 1;
            }
            if !is_break(self.char_at(index)) && index < self.src.chars.len() {
                let width = index - offset;
                return (width as isize > parent_indent).then_some(width);
            }
            offset = self.block_next_line(index);
        }
        None
    }

    fn block_next_line(&self, from: usize) -> usize {
        let index = if self.char_at(from) == '\r' && self.char_at(from + 1) == '\n' {
            from + 1
        } else {
            from
        };
        index + 1
    }

    /// The rows of the content and the offset where the last non-blank row ends.
    fn collect_rows(&mut self, indent: usize, header_end: usize) -> (Vec<String>, usize) {
        let mut rows = Vec::new();
        let mut last = header_end;
        while !self.eof() {
            let line_start = self.pos;
            let mut index = line_start;
            while self.char_at(index) == ' ' && index - line_start < indent {
                index += 1;
            }
            let end = self.block_line_end(index);
            let blank = is_blank(&self.src.chars[index..end]) && end - line_start <= indent;
            if !blank && index - line_start < indent {
                break;
            }
            if blank {
                rows.push(String::new());
            } else {
                rows.push(self.slice(index, end));
                last = end;
            }
            self.pos = end;
            self.skip_break();
        }
        (rows, last)
    }

    fn block_line_end(&self, from: usize) -> usize {
        let mut end = from;
        while end < self.src.chars.len() && !is_break(self.char_at(end)) {
            end += 1;
        }
        end
    }
}

fn chomped(rows: &[String], folded: bool, chomp: char) -> String {
    let count = rows.iter().rposition(|row| !row.is_empty()).map_or(0, |at| at + 1);
    let content = &rows[..count];
    let body = if folded { fold(content) } else { content.join("\n") };
    if chomp == '-' || count == 0 && chomp != '+' {
        return body;
    }
    let kept = if chomp == '+' { "\n".repeat(rows.len() - count) } else { String::new() };
    if count == 0 { kept } else { format!("{body}\n{kept}") }
}

fn fold(rows: &[String]) -> String {
    let mut text = String::new();
    let mut previous: Option<&str> = None;
    let mut blanks = 0;
    for line in rows {
        if line.is_empty() {
            blanks += 1;
        } else {
            text.push_str(&separator(previous, line, blanks));
            text.push_str(line);
            previous = Some(line);
            blanks = 0;
        }
    }
    text
}

/// What joins a folded line to the one before it: a space, or the line breaks it keeps.
fn separator(previous: Option<&str>, line: &str, blanks: usize) -> String {
    let Some(previous) = previous else {
        return "\n".repeat(blanks);
    };
    let indented = indents(previous) || indents(line);
    if blanks == 0 {
        return (if indented { "\n" } else { " " }).to_owned();
    }
    "\n".repeat(blanks + usize::from(indented))
}

fn indents(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}
