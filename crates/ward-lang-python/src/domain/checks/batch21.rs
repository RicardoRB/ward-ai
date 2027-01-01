//! Rules read from the text of a file, its comments and its path: line endings, form feeds, the
//! lookalike characters of strings, docstrings and comments, over-long documentation lines, and
//! the names a module file may carry.
use crate::domain::places::Places;
use crate::domain::syntax::DUNDER_MARKERS_LEN;
use super::statements::body;
use super::docstring::docstrings;
use super::file_comments::comments;
use super::helpers::unwrap_any;
use super::stdlib::is_standard;
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use std::collections::HashSet;
use ward_analysis_engine::domain::check::{leaves, text};

fn span_of(unit: &SourceUnit, from: usize, to: usize) -> Option<Span> {
    Span::from_byte_range(unit.text(), from..to).ok()
}

/// The first character of the file, or the empty start of an empty file.
fn file_start(unit: &SourceUnit) -> Hit {
    let first = unit.text().chars().next().map_or(0, char::len_utf8);
    Hit::at(span_of(unit, 0, first).unwrap_or(Span::NOWHERE))
}

fn string_ranges(root: &SyntaxNode, places: &Places<'_>) -> Vec<(usize, usize)> {
    leaves(root)
        .into_iter()
        .filter(|leaf| leaf.kind == "STRING")
        .filter_map(|leaf| places.range(&leaf.span).map(|range| (range.start, range.end)))
        .collect()
}

// ---- layout of the text ----

/// A form feed that follows blanks on its line, where it makes the indentation unclear.
#[must_use]
pub fn indented_form_feed(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    indented_form_feeds(root, unit, &Places::new(unit.text()))
}

/// The finder with the places of the file.
pub fn indented_form_feeds(root: &SyntaxNode, unit: &SourceUnit, places: &Places<'_>) -> Vec<Hit> {
    let source = unit.text();
    if !source.contains('\u{c}') {
        return Vec::new();
    }
    let strings = string_ranges(root, places);
    source
        .match_indices('\u{c}')
        .filter(|(at, _)| {
            let before = &source[source[..*at].rfind('\n').map_or(0, |n| n + 1)..*at];
            !before.is_empty()
                && before.chars().all(|c| c == ' ' || c == '\t')
                && !strings.iter().any(|(from, to)| (*from..*to).contains(at))
        })
        .filter_map(|(at, _)| places.span(at..at + 1))
        .map(Hit::at)
        .collect()
}

/// The first line that ends with a carriage return and a line feed.
#[must_use]
pub fn line_ending(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    unit.text()
        .find("\r\n")
        .and_then(|at| span_of(unit, at, at + 1))
        .map(Hit::at)
        .into_iter()
        .collect()
}

/// A file whose last line has no line ending.
#[must_use]
pub fn newline_at_end_of_file(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let source = unit.text();
    let Some(last) = source.chars().next_back().filter(|c| *c != '\n' && *c != '\r') else {
        return Vec::new();
    };
    span_of(unit, source.len() - last.len_utf8(), source.len()).map(Hit::at).into_iter().collect()
}

// ---- lookalike characters ----

/// Letters of other scripts that look like a Latin letter.
const LOOKALIKES: &str = "аеорсухіјѕАВЕКМНОРСТХІЈЅΑΒΕΖΗΙΚΜΝΟΡΤΥΧον";

/// The bidirectional controls are left to `bidirectional-unicode`, which reports them on every line.
fn invisible(c: char) -> bool {
    c == '\u{200b}'
}

/// The byte offsets of the lookalike letters that stand in a word with a Latin letter, and of the
/// invisible characters.
fn ambiguous_offsets(words: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut word: Vec<(usize, char)> = Vec::new();
    for (at, c) in words.char_indices().chain(std::iter::once((words.len(), ' '))) {
        if c.is_alphanumeric() {
            word.push((at, c));
            continue;
        }
        if invisible(c) {
            found.push(at);
        }
        if word.iter().any(|(_, w)| w.is_ascii_alphabetic()) {
            found.extend(word.iter().filter(|(_, w)| LOOKALIKES.contains(*w)).map(|(i, _)| *i));
        }
        word.clear();
    }
    found.sort_unstable();
    found
}

/// A hit at each of the byte offsets `found` of a token that starts at the byte `start`.
fn ambiguous_in(places: &Places<'_>, start: usize, token: &str, found: Vec<usize>) -> Vec<Hit> {
    found
        .into_iter()
        .filter_map(|at| {
            let c = token[at..].chars().next()?;
            let span = places.span(start + at..start + at + c.len_utf8())?;
            Some(Hit::with(span, format!("U+{:04X}", c as u32)))
        })
        .collect()
}

/// The hits of a string token, which is placed only when it has one.
fn ambiguous_in_leaf(places: &Places<'_>, leaf: &SyntaxNode) -> Vec<Hit> {
    let token = text(leaf);
    let found = ambiguous_offsets(&token);
    if found.is_empty() {
        return Vec::new();
    }
    let Some(range) = places.range(&leaf.span) else { return Vec::new() };
    ambiguous_in(places, range.start, &token, found)
}

/// A lookalike character in a string that is not a docstring.
#[must_use]
pub fn ambiguous_character_in_string(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    ambiguous_in_strings(root, &Places::new(unit.text()))
}

/// The finder with the places of the file.
pub fn ambiguous_in_strings(root: &SyntaxNode, places: &Places<'_>) -> Vec<Hit> {
    let docs: HashSet<usize> = docstrings(root).into_iter().map(|leaf| leaf.span.start_offset()).collect();
    leaves(root)
        .into_iter()
        .filter(|leaf| leaf.kind == "STRING" && !docs.contains(&leaf.span.start_offset()))
        .flat_map(|leaf| ambiguous_in_leaf(places, leaf))
        .collect()
}

/// A lookalike character in a docstring.
#[must_use]
pub fn ambiguous_character_in_docstring(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let places = Places::new(unit.text());
    docstrings(root).into_iter().flat_map(|leaf| ambiguous_in_leaf(&places, leaf)).collect()
}

/// A lookalike character in a comment.
#[must_use]
pub fn ambiguous_character_in_comment(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let places = Places::new(unit.text());
    comments(root, unit)
        .iter()
        .flat_map(|comment| ambiguous_in(&places, comment.offset, &comment.text, ambiguous_offsets(&comment.text)))
        .collect()
}

// ---- documentation lines that are too long ----

/// The span from the character `from` of a line to its end, when the line has that many.
fn rest_of_line(places: &Places<'_>, line_start: usize, line: &str, from: usize) -> Option<Span> {
    let skipped = line.char_indices().nth(from).map(|(at, _)| at)?;
    places.span(line_start + skipped..line_start + line.trim_end_matches('\r').len())
}

fn has_blank(content: &str) -> bool {
    content.trim().contains(char::is_whitespace)
}

fn long_docstring_lines(places: &Places<'_>, leaf: &SyntaxNode, max: usize) -> Vec<Hit> {
    let token = text(leaf);
    let Some(mut offset) = places.range(&leaf.span).map(|range| range.start) else { return Vec::new() };
    let mut found = Vec::new();
    for (index, line) in token.split('\n').enumerate() {
        let indent = if index == 0 { leaf.span.start_column() - 1 } else { 0 };
        let shown = line.trim_end_matches('\r');
        if indent + shown.chars().count() > max
            && has_blank(shown)
            && let Some(span) = rest_of_line(places, offset, line, max.saturating_sub(indent))
        {
            found.push(Hit::at(span));
        }
        offset += line.len() + 1;
    }
    found
}

/// A comment that a tool reads (`# type: ignore[code]`, `# noqa`, `# pragma: no cover`): its length is
/// the tool's, not the author's.
fn pragma(comment: &str) -> bool {
    let body = comment.trim_start_matches('#').trim_start();
    ["type:", "noqa", "pyright:", "pylint:", "mypy:", "pragma:", "ruff:", "fmt:", "isort:"].iter().any(|tool| body.starts_with(tool))
}

/// A docstring or comment line longer than `max` characters, except a line of one word such as a
/// link and a comment that a tool reads.
pub fn doc_line_too_long(max: usize) -> FindBoxed {
    Box::new(move |root, unit| long_doc_lines(root, unit, &Places::new(unit.text()), max))
}

/// The finder with the places of the file.
pub fn long_doc_lines(root: &SyntaxNode, unit: &SourceUnit, places: &Places<'_>, max: usize) -> Vec<Hit> {
    let mut found: Vec<Hit> =
        docstrings(root).into_iter().flat_map(|leaf| long_docstring_lines(places, leaf, max)).collect();
    for comment in comments(root, unit) {
        let indent = comment.column - 1;
        if indent + comment.text.chars().count() > max
            && has_blank(comment.text.trim_start_matches('#'))
            && !pragma(&comment.text)
            && let Some(span) = rest_of_line(places, comment.offset, &comment.text, max.saturating_sub(indent))
        {
            found.push(Hit::at(span));
        }
    }
    found
}

// ---- what the path of a file says ----

/// The file name of the unit and the module name it makes, for a `.py` file.
fn module_file(unit: &SourceUnit) -> Option<(&str, &str)> {
    let name = unit.path().rsplit('/').next()?;
    Some((name, name.strip_suffix(".py")?))
}

fn snake_case(stem: &str) -> bool {
    let mut chars = stem.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Django writes its migrations as `0001_initial.py` in a `migrations` package and loads them by
/// that name.
fn is_migration(path: &str, stem: &str) -> bool {
    let in_migrations = path.rsplit('/').nth(1) == Some("migrations");
    let numbered = stem.split_once('_').is_some_and(|(number, name)| {
        !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
            && name.starts_with(|c: char| c.is_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    });
    in_migrations && numbered
}

/// A module file whose name is not lower-case words joined with underscores, so that `import`
/// cannot name it or PEP 8 would not.
#[must_use]
pub fn invalid_module_name(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let Some((_, stem)) = module_file(unit) else { return Vec::new() };
    let named_by_the_language = stem.starts_with("__") && stem.ends_with("__");
    // a script that starts with a shebang line is run by its path, never imported
    if named_by_the_language || snake_case(stem) || unit.text().starts_with("#!") || is_migration(unit.path(), stem) {
        return Vec::new();
    }
    vec![file_start(unit)]
}

/// A module file at the top of the project that has the name of a standard-library module.
// shortcut: only a file with no folder in its path, since a package can name a submodule like a
// standard module through absolute imports; upgrade with the folders the project puts on its path.
#[must_use]
pub fn stdlib_module_shadowing(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    match module_file(unit) {
        Some((name, stem)) if name == unit.path() && !stem.starts_with("__") && is_standard(stem) => {
            vec![file_start(unit)]
        }
        _ => Vec::new(),
    }
}

fn is_init_file(unit: &SourceUnit) -> bool {
    module_file(unit).is_some_and(|(_, stem)| stem == "__init__")
}

fn dunder_or_docstring(statement: &SyntaxNode) -> bool {
    let first = leaves(statement).first().map(|leaf| text(leaf)).unwrap_or_default();
    let lone = unwrap_any(statement);
    (first.len() > DUNDER_MARKERS_LEN && first.starts_with("__") && first.ends_with("__"))
        || lone.kind == "STRING"
        || text(lone) == "..."
}

/// Whether a statement of an `__init__.py` only imports, names the exports or guards those.
fn init_statement(statement: &SyntaxNode) -> bool {
    match statement.kind.as_str() {
        "import_stmt" | "pass_stmt" => true,
        "expr_stmt" => dunder_or_docstring(statement),
        "if_stmt" | "try_stmt" => statement
            .children
            .iter()
            .filter(|child| child.kind == "block")
            .all(|block| body(block).into_iter().all(init_statement)),
        "funcdef" => statement
            .children
            .iter()
            .any(|child| child.kind == "name" && matches!(text(child).as_str(), "__getattr__" | "__dir__")),
        _ => false,
    }
}

/// A statement of an `__init__.py` that does more than import and name the exports.
#[must_use]
pub fn non_empty_init_module(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    if !is_init_file(unit) {
        return Vec::new();
    }
    body(root).into_iter().filter(|statement| !init_statement(statement)).map(|s| Hit::at(s.span)).collect()
}
