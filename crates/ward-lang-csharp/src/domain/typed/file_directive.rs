//! The rules on the `#:` directives of a file-based program, which sit in the lines at the top of
//! the file: a value with whitespace that is not quoted (`file-program-directive-whitespace`),
//! and an entry point that includes other files without a `#!` first line
//! (`file-program-shebang-missing`). Only the leading lines of directives, comments and blanks
//! are read.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;
use super::Own;

/// The rules of this module that build their own check, by name.
pub(super) const OWN_RULES: &[(&str, Own)] = &[
    ("file-program-directive-whitespace", |message| Box::new(FileDirective { message, which: Directive::Whitespace })),
    ("file-program-shebang-missing", |message| Box::new(FileDirective { message, which: Directive::Shebang })),
];

/// Which of the two rules a check runs.
#[derive(Clone, Copy)]
pub(super) enum Directive {
    Whitespace,
    Shebang,
}

pub(super) struct FileDirective {
    pub message: String,
    pub which: Directive,
}

impl RuleCheck for FileDirective {
    /// Reads the text of the file only, so no type fact is needed.
    fn matches(&self, _root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let text = unit.text();
        let ranges = match self.which {
            Directive::Whitespace => unquoted(&header(text)),
            Directive::Shebang => missing_shebang(text, &header(text)),
        };
        ranges.into_iter().filter_map(|range| Span::from_byte_range(text, range).ok()).map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

/// The `#:` lines of the leading block, each as its byte range and what follows `#:`.
fn header(text: &str) -> Vec<(std::ops::Range<usize>, &str)> {
    let mut found = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#:") {
            found.push((start..start + line.trim_end().len(), rest));
        } else if !(trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("//")) {
            break;
        }
    }
    found
}

fn unquoted(lines: &[(std::ops::Range<usize>, &str)]) -> Vec<std::ops::Range<usize>> {
    lines.iter().filter(|(_, rest)| has_unquoted_whitespace(rest)).map(|(range, _)| range.clone()).collect()
}

/// Whether the value of the directive in `rest` (the text after `#:`) holds whitespace outside quotes.
fn has_unquoted_whitespace(rest: &str) -> bool {
    let Some((kind, value)) = rest.split_once(char::is_whitespace) else { return false };
    let value = value.trim();
    let part = match kind {
        "property" => value.split_once('=').map(|(_, v)| v),
        "package" | "sdk" => value.split_once('@').map(|(_, v)| v).or_else(|| (kind == "sdk").then_some(value)),
        "project" | "ref" | "include" | "exclude" => Some(value),
        _ => None,
    };
    part.map(str::trim).is_some_and(|p| !p.contains('"') && p.contains(char::is_whitespace))
}

fn missing_shebang(text: &str, lines: &[(std::ops::Range<usize>, &str)]) -> Vec<std::ops::Range<usize>> {
    let includes = lines.iter().find(|(_, rest)| rest.split_whitespace().next() == Some("include"));
    match includes {
        Some((range, _)) if !text.starts_with("#!") => vec![range.clone()],
        _ => Vec::new(),
    }
}
