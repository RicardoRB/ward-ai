//! Lays out a [`Document`] with the Wadler fit-or-break rule: a group prints flat when it fits on
//! the rest of the current line, and breaks every line inside it otherwise.

use super::document::Document;

/// How an indentation level is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentStyle {
    /// Spaces, as many as the indent width.
    Space,
    /// One tab per level.
    Tab,
}

/// The line ending written at every break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndOfLine {
    /// `\n`.
    Lf,
    /// `\r\n`.
    Crlf,
}

/// The layout settings the printer applies. Language formatters never read these; they only say
/// where breaks may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintStyle {
    /// The widest line the printer aims for, in UTF-16 units as Java counts them.
    pub line_width: i64,
    /// How an indentation level is written.
    pub indent_style: IndentStyle,
    /// The width of one indentation level in spaces, also the column width of a tab.
    pub indent_width: i64,
    /// The line ending written at every break.
    pub end_of_line: EndOfLine,
}

/// A document waiting to be placed, with its indentation level and whether it is flat.
#[derive(Clone, Copy)]
struct Command<'a> {
    level: i64,
    flat: bool,
    document: &'a Document,
}

/// The length Java's `String.length()` gives: UTF-16 units.
fn length(text: &str) -> i64 {
    let units = if text.is_ascii() {
        text.len()
    } else {
        text.encode_utf16().count()
    };
    i64::try_from(units).unwrap_or(i64::MAX)
}

fn forces_break(document: &Document) -> bool {
    match document {
        Document::Line { forced, .. } => *forced,
        Document::Indent(body) | Document::Group(body) => forces_break(body),
        Document::IfBreak { broken, flat } => forces_break(broken) || forces_break(flat),
        Document::Concat(parts) => parts.iter().any(forces_break),
        Document::Text(_) => false,
    }
}

/// Queues the parts of a container so that the first part is placed next.
fn push_parts<'a>(target: &mut Vec<Command<'a>>, parent: Command<'a>, parts: &'a [Document]) {
    for part in parts.iter().rev() {
        target.push(Command {
            document: part,
            ..parent
        });
    }
}

/// The alternative an if-break prints for the command: flat when the group is flat.
fn chosen<'a>(command: Command<'a>, broken: &'a Document, flat: &'a Document) -> &'a Document {
    if command.flat { flat } else { broken }
}

/// Queues the parts of a container, so that the measure reads them next.
fn expand<'a>(next: Command<'a>, expanding: &mut Vec<Command<'a>>) {
    match next.document {
        Document::Concat(parts) => push_parts(expanding, next, parts),
        Document::Indent(body) => expanding.push(Command {
            level: next.level + 1,
            document: body,
            ..next
        }),
        Document::Group(body) => expanding.push(Command {
            flat: next.flat && !forces_break(body),
            document: body,
            ..next
        }),
        Document::IfBreak { broken, flat } => expanding.push(Command {
            document: chosen(next, broken, flat),
            ..next
        }),
        Document::Text(_) | Document::Line { .. } => {}
    }
}

/// The width a command adds to its line before any break, and the queue of its parts.
fn measure<'a>(next: Command<'a>, expanding: &mut Vec<Command<'a>>) -> i64 {
    match next.document {
        Document::Text(text) => text.find('\n').map_or_else(|| length(text), |at| length(&text[..at])),
        Document::Line { flat, forced } => {
            if *forced || !next.flat {
                0
            } else {
                length(flat)
            }
        }
        _ => {
            expand(next, expanding);
            0
        }
    }
}

/// Tells whether a command ends the line when measured: a break, or text with a newline.
fn ends_line(next: Command<'_>) -> bool {
    match next.document {
        Document::Line { forced, .. } => *forced || !next.flat,
        Document::Text(text) => text.contains('\n'),
        _ => false,
    }
}

/// Prints documents in one style; it holds nothing else, so one printer serves every document.
#[derive(Debug, Clone, Copy)]
pub struct DocPrinter {
    style: PrintStyle,
}

impl DocPrinter {
    /// A printer for one style.
    #[must_use]
    pub const fn new(style: PrintStyle) -> Self {
        Self { style }
    }

    /// Prints a document whose text uses `\n` line endings; every break is written as the style's
    /// line ending.
    #[must_use]
    pub fn print(&self, document: &Document) -> String {
        let mut layout = Layout::new(self.style);
        layout.run(document);
        let text = layout.out;
        if self.style.end_of_line == EndOfLine::Crlf {
            text.replace('\n', "\r\n")
        } else {
            text
        }
    }
}

/// The state of one print: the output so far, the pending commands and the column.
struct Layout<'a> {
    style: PrintStyle,
    out: String,
    pending: Vec<Command<'a>>,
    column: i64,
}

impl<'a> Layout<'a> {
    const fn new(style: PrintStyle) -> Self {
        Self {
            style,
            out: String::new(),
            pending: Vec::new(),
            column: 0,
        }
    }

    fn run(&mut self, root: &'a Document) {
        self.pending.push(Command {
            level: 0,
            flat: false,
            document: root,
        });
        while let Some(command) = self.pending.pop() {
            self.place(command);
        }
    }

    fn place(&mut self, command: Command<'a>) {
        match command.document {
            Document::Line { flat, forced } => self.place_line(command, flat, *forced),
            Document::Group(body) => self.place_group(command, body),
            _ => self.emit(command),
        }
    }

    fn emit(&mut self, command: Command<'a>) {
        match command.document {
            Document::Text(text) => self.write_text(text),
            Document::Concat(parts) => push_parts(&mut self.pending, command, parts),
            Document::Indent(body) => self.pending.push(Command {
                level: command.level + 1,
                document: body,
                ..command
            }),
            Document::IfBreak { broken, flat } => self.pending.push(Command {
                document: chosen(command, broken, flat),
                ..command
            }),
            Document::Line { .. } | Document::Group(_) => {}
        }
    }

    fn place_line(&mut self, command: Command<'a>, flat: &str, forced: bool) {
        if command.flat && !forced {
            self.write_text(flat);
        } else {
            self.break_line(command.level);
        }
    }

    fn place_group(&mut self, command: Command<'a>, body: &'a Document) {
        let flat = command.flat
            || (!forces_break(body)
                && self.fits(
                    self.style.line_width - self.column,
                    Command {
                        level: command.level,
                        flat: true,
                        document: body,
                    },
                ));
        self.pending.push(Command {
            flat,
            document: body,
            ..command
        });
    }

    /// Tells whether the candidate, printed flat, fits before the line width is exceeded and before
    /// the first break among the pending commands that follow it on the same line.
    fn fits(&self, width: i64, candidate: Command<'a>) -> bool {
        let mut expanding = vec![candidate];
        let mut rest = self.pending.iter().rev();
        let mut remaining = width;
        while remaining >= 0 {
            let next = match expanding.pop() {
                Some(next) => next,
                None => match rest.next() {
                    Some(next) => *next,
                    None => return true,
                },
            };
            remaining -= measure(next, &mut expanding);
            if ends_line(next) {
                return remaining >= 0;
            }
        }
        false
    }

    fn break_line(&mut self, level: i64) {
        self.out.push('\n');
        let indentation = level * self.style.indent_width;
        let count = usize::try_from(if self.style.indent_style == IndentStyle::Tab {
            level
        } else {
            indentation
        })
        .unwrap_or(0);
        let unit = if self.style.indent_style == IndentStyle::Tab { '\t' } else { ' ' };
        self.out.extend(std::iter::repeat_n(unit, count));
        self.column = indentation;
    }

    fn write_text(&mut self, text: &str) {
        self.out.push_str(text);
        self.column = text.rfind('\n').map_or_else(
            || self.column + length(text),
            |at| length(&text[at + 1..]),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(width: i64, indent_style: IndentStyle, end_of_line: EndOfLine) -> PrintStyle {
        PrintStyle { line_width: width, indent_style, indent_width: 4, end_of_line }
    }

    fn print(document: &Document, width: i64) -> String {
        DocPrinter::new(style(width, IndentStyle::Space, EndOfLine::Lf)).print(document)
    }

    fn call() -> Document {
        Document::group(Document::concat(vec![
            Document::text("f("),
            Document::indent(Document::concat(vec![Document::soft_line(), Document::text("alpha,"), Document::line(), Document::text("beta")])),
            Document::soft_line(),
            Document::text(")"),
        ]))
    }

    #[test]
    fn a_group_that_fits_prints_flat() {
        assert_eq!(print(&call(), 40), "f(alpha, beta)");
    }

    #[test]
    fn a_group_that_does_not_fit_breaks_every_line_in_it() {
        assert_eq!(print(&call(), 10), "f(\n    alpha,\n    beta\n)");
    }

    #[test]
    fn a_hard_line_breaks_its_group() {
        let group = Document::group(Document::concat(vec![Document::text("a"), Document::hard_line(), Document::text("b")]));
        assert_eq!(print(&group, 100), "a\nb");
    }

    #[test]
    fn if_break_chooses_by_the_mode_of_its_group() {
        let body = Document::concat(vec![Document::text("x"), Document::line(), Document::if_break(Document::text(","), Document::text(";"))]);
        let group = Document::group(body);
        assert_eq!(print(&group, 100), "x ;");
        assert_eq!(print(&group, 1), "x\n,");
    }

    #[test]
    fn tabs_and_crlf_are_written_as_asked() {
        let nested = Document::indent(Document::indent(Document::concat(vec![Document::hard_line(), Document::text("z")])));
        let printer = DocPrinter::new(style(100, IndentStyle::Tab, EndOfLine::Crlf));
        assert_eq!(printer.print(&nested), "\r\n\t\tz");
    }

    #[test]
    fn width_counts_utf16_units_like_java() {
        let wide = Document::group(Document::concat(vec![Document::text("😀😀"), Document::line(), Document::text("b")]));
        assert_eq!(print(&wide, 6), "😀😀 b");
        assert_eq!(print(&wide, 5), "😀😀\nb");
    }

    #[test]
    fn a_break_writes_the_indentation_of_the_next_line_at_once() {
        let document = Document::indent(Document::concat(vec![Document::text("a"), Document::hard_line()]));
        assert_eq!(print(&document, 100), "a\n    ");
    }
}
