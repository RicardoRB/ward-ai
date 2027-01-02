//! Checks on the text of a whole file that a project configures: patterns over the text, over the
//! lines, over the file name, and the line ending. A check with no pattern reports nothing.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The span of the code points `start..end` of `chars`; `fallback` when the offsets do not fit a span.
fn place(chars: &[char], start: usize, end: usize, fallback: Span) -> Span {
    let at = |offset: usize| {
        let before = &chars[..offset.min(chars.len())];
        let line = before.iter().filter(|c| **c == '\n').count() + 1;
        let column = before.iter().rev().take_while(|c| **c != '\n').count() + 1;
        (line, column)
    };
    let end = end.max(start + 1);
    let ((first_line, first_column), (last_line, last_column)) = (at(start), at(end));
    Span::new(first_line, first_column, last_line, last_column, start, end).unwrap_or(fallback)
}

fn comment_ranges(root: &SyntaxNode) -> Vec<(usize, usize)> {
    all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "comment")
        .map(|n| (n.span.start_offset(), n.span.end_offset()))
        .collect()
}

/// What a pattern over the whole text of a file looks for.
pub struct TextPattern {
    /// The pattern, compiled to match at line boundaries.
    pub pattern: JavaRegex,
    /// How the pattern is written, for the message.
    pub written: String,
    /// Leave out the matches that start inside a comment.
    pub ignore_comments: bool,
}

fn matches_in(text: &str, root: &SyntaxNode, config: &TextPattern) -> Vec<(usize, usize)> {
    let comments = if config.ignore_comments { comment_ranges(root) } else { Vec::new() };
    config
        .pattern
        .find_all(text)
        .into_iter()
        .filter(|(start, _)| !comments.iter().any(|(from, to)| (*from..*to).contains(start)))
        .collect()
}

/// A pattern the file must contain (`illegal` false), or must not (`illegal` true: every match is
/// reported).
pub fn regexp_file(config: TextPattern, illegal: bool) -> FindBoxed {
    Box::new(move |root, unit| {
        let chars: Vec<char> = unit.text().chars().collect();
        let found = matches_in(unit.text(), root, &config);
        if illegal {
            let value = format!("the text matches the forbidden pattern {}", config.written);
            return found.into_iter().map(|(s, e)| Hit::with(place(&chars, s, e, root.span), value.clone())).collect();
        }
        if found.is_empty() {
            let value = format!("the file does not contain the required pattern {}", config.written);
            return vec![Hit::with(place(&chars, 0, 1, root.span), value)];
        }
        Vec::new()
    })
}

/// How often a pattern may occur in a file, and whether it is read line by line.
pub struct Count {
    /// Read each line alone; otherwise the whole text, so a match can span lines.
    pub by_line: bool,
    /// The fewest matches the file must have.
    pub minimum: usize,
    /// The most matches the file may have; each one beyond is reported.
    pub maximum: usize,
}

fn line_matches(text: &str, root: &SyntaxNode, config: &TextPattern) -> Vec<(usize, usize)> {
    let comments = if config.ignore_comments { comment_ranges(root) } else { Vec::new() };
    let mut found = Vec::new();
    let mut base = 0;
    for line in text.split('\n') {
        let length = line.chars().count();
        let bare = line.strip_suffix('\r').unwrap_or(line);
        for (start, end) in config.pattern.find_all(bare) {
            if !comments.iter().any(|(from, to)| (*from..*to).contains(&(base + start))) {
                found.push((base + start, base + end));
            }
        }
        base += length + 1;
    }
    found
}

/// A file with more matches of the pattern than its maximum, or fewer than its minimum.
pub fn pattern_count(config: TextPattern, count: Count) -> FindBoxed {
    Box::new(move |root, unit| {
        let chars: Vec<char> = unit.text().chars().collect();
        let found = if count.by_line { line_matches(unit.text(), root, &config) } else { matches_in(unit.text(), root, &config) };
        let mut hits: Vec<Hit> = found
            .iter()
            .skip(count.maximum)
            .map(|&(s, e)| Hit::with(place(&chars, s, e, root.span), format!("the text matches the pattern {}", config.written)))
            .collect();
        if found.len() < count.minimum {
            let value = format!("the pattern {} matches {} times, fewer than the {} required", config.written, found.len(), count.minimum);
            hits.push(Hit::with(place(&chars, 0, 1, root.span), value));
        }
        hits
    })
}

/// What the path of a file is matched against.
pub struct FileName {
    /// The folder the file sits in must match this, when set; other folders are not looked at.
    pub folder: Option<JavaRegex>,
    /// The name of the file must match this, when set.
    pub name: Option<JavaRegex>,
    /// Report the files that match; otherwise the files that do not.
    pub report_match: bool,
    /// Match the name without its extension.
    pub without_extension: bool,
}

/// A file whose name (and folder) match, or do not match, the configured patterns.
pub fn regexp_on_filename(config: FileName) -> FindBoxed {
    Box::new(move |root, unit| {
        if config.folder.is_none() && config.name.is_none() {
            return Vec::new();
        }
        let (folder, file) = unit.path().rsplit_once('/').unwrap_or(("", unit.path()));
        let name = if config.without_extension { file.rsplit_once('.').map_or(file, |(stem, _)| stem) } else { file };
        if !config.folder.as_ref().is_none_or(|p| p.is_match(folder)) {
            return Vec::new();
        }
        let reported = config.name.as_ref().map_or(config.report_match, |p| p.is_match(name) == config.report_match);
        let value = if config.report_match { "matches" } else { "does not match" };
        let chars: Vec<char> = unit.text().chars().collect();
        if reported { vec![Hit::with(place(&chars, 0, 1, root.span), format!("{file} {value} the configured file pattern"))] } else { Vec::new() }
    })
}

/// The first line of a file that ends with another line ending than `expected` (`lf`, `crlf` or `cr`).
pub fn line_ending(expected: &str) -> FindBoxed {
    let expected = expected.to_owned();
    Box::new(move |root, unit| {
        let chars: Vec<char> = unit.text().chars().collect();
        let mut line = 1;
        let mut at = 0;
        while at < chars.len() {
            let found = match chars[at] {
                '\r' if chars.get(at + 1) == Some(&'\n') => Some(("crlf", 2)),
                '\r' => Some(("cr", 1)),
                '\n' => Some(("lf", 1)),
                _ => None,
            };
            if let Some((kind, width)) = found {
                if kind != expected {
                    let start = chars[..at].iter().rposition(|c| *c == '\n').map_or(0, |p| p + 1);
                    return vec![Hit::with(place(&chars, start, at.max(start + 1), root.span), format!("{kind} instead of {expected}, on line {line}"))];
                }
                line += 1;
                at += width;
            } else {
                at += 1;
            }
        }
        Vec::new()
    })
}
