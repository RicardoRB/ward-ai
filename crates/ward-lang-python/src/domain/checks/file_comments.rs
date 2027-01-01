//! The comments of a file, read from its lines with the string literals of the tree blanked, and
//! the rules over their text and place: tag comments, empty comments, the encoding declaration
//! and the shebang line. The Python tree holds no comment nodes.
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The tag that starts a to-do comment.
const TODO_TAG: &str = "todo";
/// The digits of a year in a copyright notice.
const YEAR_DIGITS: usize = 4;
/// How far into the file, in bytes, a copyright notice may start.
const NOTICE_WINDOW_BYTES: usize = 4096;

/// One comment: where its `#` stands and what it says.
pub(super) struct Comment {
    pub(super) line: usize,
    pub(super) column: usize,
    pub(super) text: String,
    pub(super) own_line: bool,
    pub(super) offset: usize,
}

impl Comment {
    pub(super) fn span(&self) -> Span {
        let length = self.text.chars().count();
        Span::new(self.line, self.column, self.line, self.column + length, self.offset, self.offset + self.text.len())
            .unwrap_or(Span::NOWHERE)
    }

    pub(super) fn hit(&self) -> Hit {
        Hit::at(self.span())
    }

    /// The text after the `#` signs and the blanks that follow them.
    pub(super) fn body(&self) -> &str {
        self.text.trim_start_matches('#').trim()
    }
}

fn is_string_token(token: &str) -> bool {
    let rest = token.trim_start_matches(['r', 'R', 'b', 'B', 'u', 'U', 'f', 'F']);
    token.len() - rest.len() <= 2 && (rest.starts_with('"') || rest.starts_with('\''))
}

/// Blanks the characters of a string token; a token has the line and column where it starts and
/// its own text, which may cover several lines.
fn blank(lines: &mut [Vec<char>], start: Span, token: &str) {
    let parts: Vec<&str> = token.split('\n').collect();
    for (index, part) in parts.iter().enumerate() {
        let Some(line) = lines.get_mut(start.start_line() - 1 + index) else { return };
        let from = if index == 0 { start.start_column().saturating_sub(1) } else { 0 };
        let to = (from + part.chars().count()).min(line.len());
        line.iter_mut().take(to).skip(from).for_each(|c| *c = ' ');
    }
}

/// The comments of the file, in source order.
pub(super) fn comments(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Comment> {
    let originals: Vec<&str> = unit.text().split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect();
    let mut blanked: Vec<Vec<char>> = originals.iter().map(|line| line.chars().collect()).collect();
    leaves(root).into_iter().map(|token| (token, text(token))).filter(|(_, own)| is_string_token(own)).for_each(|(token, own)| blank(&mut blanked, token.span, &own));
    let mut offset = 0;
    let mut found = Vec::new();
    for (index, original) in originals.iter().enumerate() {
        if let Some(at) = blanked[index].iter().position(|c| *c == '#') {
            let comment: String = original.chars().skip(at).collect();
            let before: String = original.chars().take(at).collect();
            found.push(Comment {
                line: index + 1,
                column: at + 1,
                text: comment.trim_end().to_owned(),
                own_line: before.trim().is_empty(),
                offset: offset + before.len(),
            });
        }
        offset += original.len() + 1;
    }
    found
}

fn tag(root: &SyntaxNode, unit: &SourceUnit, word: &str) -> Vec<Hit> {
    comments(root, unit)
        .iter()
        .filter(|comment| {
            let body = comment.body();
            body.len() >= word.len()
                && body.is_char_boundary(word.len())
                && body[..word.len()].eq_ignore_ascii_case(word)
                && !body[word.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
        .map(Comment::hit)
        .collect()
}

/// A comment that starts with the tag FIXME.
#[must_use]
pub fn fixme_comment(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    tag(root, unit, "FIXME")
}

/// A comment that starts with the tag HACK.
#[must_use]
pub fn hack_comment(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    tag(root, unit, "HACK")
}

/// A comment that starts with the tag XXX.
#[must_use]
pub fn xxx_comment(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    tag(root, unit, "XXX")
}

/// A `#` with nothing after it, unless it separates two paragraphs of a comment block.
#[must_use]
pub fn empty_comment(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let all = comments(root, unit);
    let own = |line: usize| all.iter().any(|c| c.line == line && c.own_line && !c.body().is_empty());
    all.iter()
        .filter(|c| c.body().is_empty() && !c.text.starts_with("#!") && !(c.own_line && own(c.line.saturating_sub(1)) && own(c.line + 1)))
        .map(Comment::hit)
        .collect()
}

/// A UTF-8 encoding declaration on one of the first two lines, which Python 3 assumes anyway.
#[must_use]
pub fn utf8_encoding_declaration(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    // the declaration counts on line 2 only when line 1 is blank or a comment too
    let first = unit.text().lines().next().unwrap_or_default().trim_start();
    let allowed = first.is_empty() || first.starts_with('#');
    comments(root, unit)
        .iter()
        .filter(|c| c.own_line && declares_utf8(&c.text) && (c.line == 1 || (c.line == 2 && allowed)))
        .map(Comment::hit)
        .collect()
}

fn declares_utf8(comment: &str) -> bool {
    let lower = comment.to_ascii_lowercase();
    let Some(at) = lower.find("coding") else { return false };
    let rest = lower[at + "coding".len()..].trim_start_matches([':', '=']);
    let named = lower[at + "coding".len()..].starts_with([':', '=']);
    let rest = rest.trim_start();
    let after = rest.strip_prefix("utf-8").or_else(|| rest.strip_prefix("utf8"));
    named && after.is_some_and(|tail| !tail.starts_with(|c: char| c.is_alphanumeric() || c == '_') && !tail.starts_with("-sig"))
}

/// A shebang line that starts after blanks.
#[must_use]
pub fn shebang_leading_whitespace(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    comments(root, unit).iter().filter(|c| c.line == 1 && c.text.starts_with("#!") && c.column > 1).map(Comment::hit).collect()
}

/// Whether the shebang names Python, or a tool that runs the file with it.
fn runs_python(shebang: &str) -> bool {
    ["python", "pytest", "uv run"].iter().any(|runner| shebang.contains(runner))
}

/// A shebang line that names no Python interpreter.
#[must_use]
pub fn shebang_missing_python(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    comments(root, unit)
        .iter()
        .filter(|c| c.line == 1 && c.column == 1 && c.text.starts_with("#!") && !runs_python(&c.text))
        .map(Comment::hit)
        .collect()
}

/// A shebang line that is not the first line of the file.
#[must_use]
pub fn shebang_not_first_line(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    comments(root, unit).iter().filter(|c| c.line > 1 && c.column == 1 && c.text.starts_with("#!")).map(Comment::hit).collect()
}

/// The parts of a comment that starts with the tag TODO, in any case.
struct Todo<'a> {
    tag: &'a str,
    has_author: bool,
    colon: bool,
    /// What follows the colon, or what follows the tag and the author when there is no colon.
    after: &'a str,
}

fn todo_of(comment: &Comment) -> Option<Todo<'_>> {
    let body = comment.body();
    let tag = body.get(..TODO_TAG.len()).filter(|tag| tag.eq_ignore_ascii_case(TODO_TAG))?;
    let mut rest = &body[TODO_TAG.len()..];
    if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let has_author = rest.starts_with('(') && rest.contains(')');
    if has_author {
        rest = &rest[rest.find(')')? + 1..];
    }
    let colon = rest.starts_with(':');
    Some(Todo { tag, has_author, colon, after: rest.strip_prefix(':').unwrap_or(rest) })
}

fn todo_hits(root: &SyntaxNode, unit: &SourceUnit, wrong: impl Fn(&Todo<'_>) -> bool) -> Vec<Hit> {
    comments(root, unit).iter().filter(|c| todo_of(c).is_some_and(|todo| wrong(&todo))).map(Comment::hit).collect()
}

/// A TODO comment whose tag is not written in capitals.
#[must_use]
pub fn invalid_todo_capitalization(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    todo_hits(root, unit, |todo| todo.tag != "TODO")
}

/// A TODO comment without the name of its author in parentheses.
#[must_use]
pub fn missing_todo_author(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    todo_hits(root, unit, |todo| !todo.has_author)
}

/// A TODO comment without the colon after the tag or the author.
#[must_use]
pub fn missing_todo_colon(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    todo_hits(root, unit, |todo| !todo.colon)
}

/// A TODO comment that says nothing after the tag.
#[must_use]
pub fn missing_todo_description(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    todo_hits(root, unit, |todo| todo.after.trim().is_empty())
}

/// A TODO comment whose colon is followed by a character that is not a blank.
#[must_use]
pub fn missing_space_after_todo_colon(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    todo_hits(root, unit, |todo| todo.colon && todo.after.starts_with(|c: char| !c.is_whitespace()))
}

/// Whether `text` holds the word copyright followed by a year, as `Copyright (c) 2026`.
fn has_notice(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.match_indices("copyright").any(|(at, word)| {
        let rest = lower[at + word.len()..].trim_start();
        let rest = rest.strip_prefix("(c)").map_or(rest, str::trim_start);
        rest.get(..YEAR_DIGITS).is_some_and(|year| year.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// A file that has code and holds no copyright notice with a year in a comment among its first
/// 4096 bytes.
#[must_use]
pub fn missing_copyright_notice(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let code = !root.children.is_empty() && !unit.text().trim().is_empty();
    let noticed = comments(root, unit).iter().any(|c| c.offset < NOTICE_WINDOW_BYTES && has_notice(&c.text));
    let first = unit.text().lines().next().unwrap_or_default();
    let span = Span::new(1, 1, 1, first.chars().count() + 1, 0, first.len()).unwrap_or(Span::NOWHERE);
    if code && !noticed { vec![Hit::at(span)] } else { Vec::new() }
}

/// Whether `text` reads as a type and not as a sentence: no two words side by side.
fn reads_as_type(text: &str) -> bool {
    let (mut word, mut spaced) = (false, false);
    for c in text.chars() {
        if c.is_alphanumeric() || c == '_' {
            if word && spaced {
                return false;
            }
            (word, spaced) = (true, false);
        } else if c == ' ' {
            spaced = word;
        } else if ".,[]()|*->".contains(c) {
            (word, spaced) = (false, false);
        } else {
            return false;
        }
    }
    true
}

/// A comment that gives a type with `# type:`, which an annotation says.
#[must_use]
pub fn legacy_type_comment(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    comments(root, unit)
        .iter()
        .filter(|c| {
            c.body().strip_prefix("type:").map(str::trim).is_some_and(|rest| !rest.is_empty() && !rest.starts_with("ignore") && reads_as_type(rest))
        })
        .map(Comment::hit)
        .collect()
}
