//! Repairs for line breaks and comments that separate statements in a way that
//! tree-sitter-javascript does not read. Each one overwrites single characters by ASCII ones, so
//! every offset stays, and the builder reads the code and the comments from the original text.

use super::code::Code;
use super::lines::plain_line_ends;
use super::edits::change;
use super::view::View;
use ward_frontend_core::infrastructure::repair::Edit;
use crate::infrastructure::typescript::flow::kind::Kind;
use crate::infrastructure::typescript::flow::lexer::{Raw, lex};
use crate::infrastructure::typescript::flow::lexer_default::is_line_terminator;
use std::ops::Range;

const HTML_OPEN: [char; 4] = ['<', '!', '-', '-'];
const HTML_CLOSE: [char; 3] = ['-', '-', '>'];
/// The shortest block comment that has room for a line break before it: `/***/`.
const ROOM_FOR_LINE_BREAK: usize = 5;
/// `/**/`: a shorter line comment cannot become a block comment.
const SHORTEST_BLOCK_COMMENT: usize = 4;
/// shortcut: a file with more HTML comments nested in what the lexer reads as one stays a syntax
/// error; raise it when a real file needs more.
const HTML_COMMENT_PASSES: usize = 8;

/// Returns `text` with each lone carriage return as a line break, each HTML comment as a line
/// comment, and a line break before each block comment that holds one.
pub(super) fn normalize_line_breaks(text: &[char]) -> Vec<char> {
    let mut out: Vec<char> = text.to_vec();
    let holds = |sign: &[char]| text.windows(sign.len()).any(|window| window == sign);
    if !(holds(&['\r']) || holds(&HTML_OPEN) || holds(&HTML_CLOSE) || holds(&['/', '*'])) {
        return out;
    }
    for at in 0..out.len() {
        if out[at] == '\r' && out.get(at + 1) != Some(&'\n') {
            out[at] = '\n';
        }
    }
    for _ in 0..HTML_COMMENT_PASSES {
        if !hide_html_comments(&mut out) {
            break;
        }
    }
    let tokens = lex(&out, false);
    for (at, comment) in tokens.iter().enumerate().filter(|(_, raw)| raw.kind == Kind::MultiLineComment) {
        break_line_before(&mut out, at.checked_sub(1).map(|before| &tokens[before]), comment);
    }
    out
}

/// Turns the first `<!--` of each line, and a `-->` that starts a line, into `//`; returns whether
/// it found one. The rest of the line may hold more of them, which are then in the comment.
fn hide_html_comments(out: &mut [char]) -> bool {
    let mut found = false;
    let mut line_is_empty = true;
    let mut last_line = 0;
    for raw in lex(out, false) {
        let rest = &out[raw.start..];
        let length = if is_text(raw.kind) {
            0
        } else if rest.starts_with(&HTML_OPEN) && raw.line != last_line {
            HTML_OPEN.len()
        } else if line_is_empty && rest.starts_with(&HTML_CLOSE) {
            HTML_CLOSE.len()
        } else {
            0
        };
        if length > 0 {
            out[raw.start..raw.start + length].fill('/');
            last_line = raw.line;
            found = true;
        }
        let breaks = out[raw.start..raw.stop].iter().any(|c| is_line_terminator(*c));
        line_is_empty = breaks || line_is_empty && !raw.default;
    }
    found
}

/// Whether a token is a comment or text, in which `<!--` starts no comment.
fn is_text(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::MultiLineComment | Kind::SingleLineComment | Kind::StringLiteral | Kind::TemplateStringAtom | Kind::JsxText | Kind::JsxStringLiteral
    )
}

/// Puts a line break before `comment` when it holds one: in the blank before it, or in its first
/// character, and then `/*` moves by one (see `whole_comment`).
fn break_line_before(out: &mut [char], before: Option<&Raw>, comment: &Raw) {
    if !out[comment.start..comment.stop].iter().any(|c| is_line_terminator(*c)) {
        return;
    }
    if before.is_some_and(|raw| raw.kind == Kind::WhiteSpaces) && out[comment.start - 1].is_ascii_whitespace() {
        out[comment.start - 1] = '\n';
    } else if comment.stop - comment.start >= ROOM_FOR_LINE_BREAK && out[comment.start + 2].is_ascii() && !is_line_terminator(out[comment.start + 2]) {
        let moved = ['\n', '/', '*'];
        out[comment.start..comment.start + moved.len()].copy_from_slice(&moved);
    }
}

/// The line breaks of the text before token `i` and after the last one, as tree-sitter reads them:
/// lone carriage returns, HTML comments and line breaks in block comments.
pub(super) fn line_breaks(view: &View, i: usize) -> Vec<Edit> {
    let last = i + 1 == view.code.tokens.len();
    let from = i.checked_sub(1).map_or(0, |before| view.code.tokens[before].stop);
    let to = if last { view.chars.len() } else { view.code.tokens[i].stop };
    let lexed: String = view.gap(from, to).iter().collect();
    let range = view.byte(from)..view.byte(to);
    if lexed.len() != range.len() || lexed == view.text[range.clone()] {
        return Vec::new();
    }
    // A blank outside ASCII before the new line break would hide it, so both change together.
    change(&view.text, range, plain_line_ends(&lexed).as_bytes())
}

/// A `;` after a statement or class field that ends at a line break and that tree-sitter-javascript
/// joins to the next line.
pub(super) fn statement_end(view: &View, at: usize) -> Vec<Edit> {
    let code = &view.code;
    let ends = at + 1 < code.tokens.len()
        && code.on_new_line(at + 1)
        && code.text(at + 1) != ";"
        && (ends_at_line_break(code, at) || is_field_name(code, at));
    if !ends {
        return Vec::new();
    }
    let gap = view.end(at)..view.range(at + 1).start;
    let mut chars = view.gap(code.tokens[at].stop, code.tokens[at + 1].start);
    end_statement(&mut chars);
    change(&view.text, gap, chars.iter().collect::<String>().as_bytes())
}

/// The lines of a `let` and its pattern, of a method name and its parameters, or of a modifier and
/// its member, joined.
pub(super) fn joined_lines(view: &View, at: usize) -> Vec<Edit> {
    let code = &view.code;
    if at + 1 >= code.tokens.len() {
        return Vec::new();
    }
    let pattern = code.text(at) == "let" && matches!(code.text(at + 1), "{" | "[");
    if !(pattern || is_method_name(code, at) || is_modifier(code, at)) {
        return Vec::new();
    }
    let gap = view.end(at)..view.range(at + 1).start;
    let mut chars = view.gap(code.tokens[at].stop, code.tokens[at + 1].start);
    join_lines(&mut chars);
    let joined: String = chars.iter().collect();
    if joined.len() != gap.len() {
        return Vec::new();
    }
    change(&view.text, gap, joined.as_bytes())
}

/// Puts a `;` at the start of `gap`, or at its end after a comment.
fn end_statement(gap: &mut [char]) {
    let first = gap.iter().position(|c| c.is_ascii_whitespace()).filter(|at| *at == 0);
    let last = gap.len().checked_sub(1).filter(|at| gap[*at].is_ascii_whitespace());
    if let Some(at) = first.or(last) {
        gap[at] = ';';
    }
}

/// Puts `gap`, blanks and comments, on one line: a line comment becomes a block comment.
fn join_lines(gap: &mut [char]) {
    let comments: Vec<Range<usize>> = lex(gap, false).iter().filter(|raw| raw.kind == Kind::SingleLineComment).map(|raw| raw.start..raw.stop).collect();
    for comment in comments.into_iter().filter(|comment| comment.len() >= SHORTEST_BLOCK_COMMENT) {
        let last = comment.end - 1;
        for at in comment.start..last {
            if gap[at] == '*' && gap[at + 1] == '/' {
                gap[at] = '_';
            }
        }
        gap[comment.start + 1] = '*';
        gap[last - 1..=last].copy_from_slice(&['*', '/']);
    }
    gap.iter_mut().filter(|c| matches!(c, '\n' | '\r')).for_each(|c| *c = ' ');
}

/// `break` or `continue`, with or without a label, or the attributes of a module:
/// `with { type: "json" }`.
fn ends_at_line_break(code: &Code, at: usize) -> bool {
    let is_jump = |word: usize| matches!(code.text(word), "break" | "continue") && code.before(word, 1) != ".";
    let jump = is_jump(at) || code.is_word(at) && !code.on_new_line(at) && at.checked_sub(1).is_some_and(is_jump);
    let attributes = code.text(at) == "}"
        && code.tokens[at].pair.is_some_and(|open| {
            code.before(open, 1) == "with" && open.checked_sub(2).is_some_and(|string| code.tokens[string].kind == Kind::StringLiteral)
        });
    jump || attributes
}

/// A class field with no value before a member that starts with `[` or `*`. `static`, `get` and
/// `set` before a computed name belong to it, and so does `static` before a generator.
fn is_field_name(code: &Code, at: usize) -> bool {
    let next = code.text(at + 1);
    let first = if code.text(at) == "]" { code.tokens[at].pair.unwrap_or(at) } else { at };
    let modifier = code.text(at) == "static" || next == "[" && matches!(code.text(at), "get" | "set");
    let starts_member = matches!(code.before(first, 1), "{" | "}" | ";" | "static") || code.starts_after_line_break(first);
    matches!(next, "[" | "*") && (first != at || code.is_word(at)) && !modifier && starts_member && code.in_class_body(first)
}

/// `static`, `get` or `set` before a member name on the next line.
fn is_modifier(code: &Code, at: usize) -> bool {
    let named = code.is_word(at + 1) || code.tokens.get(at + 1).is_some_and(|token| token.kind == Kind::StringLiteral);
    matches!(code.text(at), "static" | "get" | "set") && code.on_new_line(at + 1) && named && code.in_class_body(at)
}

/// A name in a class body whose parameters start the next line.
fn is_method_name(code: &Code, at: usize) -> bool {
    let named = code.is_word(at) || code.tokens[at].kind == Kind::StringLiteral;
    named && code.text(at + 1) == "(" && code.on_new_line(at + 1) && code.in_class_body(at)
}

/// The `}` that ends the function or class of `export default`, when `default` stands at `at`: a
/// declaration, which needs no `;` or line break before the next statement.
pub(super) fn default_export_end(code: &Code, at: usize) -> Option<usize> {
    let default = code.text(at) == "default" && code.before(at, 1) == "export";
    let named = if code.text(at + 1) == "async" { at + 2 } else { at + 1 };
    if !default || !matches!(code.text(named), "function" | "class") {
        return None;
    }
    let body = (named..code.tokens.len()).find(|open| code.text(*open) == "{" && code.tokens[*open].around == code.tokens[at].around)?;
    code.tokens[body].pair
}
