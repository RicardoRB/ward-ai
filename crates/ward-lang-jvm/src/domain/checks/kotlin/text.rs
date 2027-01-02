//! The Kotlin checks of the `text` family: they read the file text, not the tree, since the tree
//! drops whitespace.
use crate::domain::checks::kotlin::source_tokens::tokens;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a non-empty file whose text does not end with a line feed, as detekt's
/// `NewLineAtEndOfFile` does. The finding covers the whole file.
pub struct NewLineAtEndOfFileCheck {
    /// The message of the finding.
    pub message: String,
}

impl RuleCheck for NewLineAtEndOfFileCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let text = unit.text();
        if text.is_empty() || text.ends_with('\n') {
            return Vec::new();
        }
        vec![RuleMatch::at(root.span, self.message.clone())]
    }
}

/// Reports each line that ends in spaces or tabs, as detekt's `TrailingWhitespace` does. The
/// finding covers the trailing blanks of the line; a carriage return before the line feed is not
/// blank.
pub struct TrailingWhitespaceCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for TrailingWhitespaceCheck {
    fn matches(&self, _root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let mut line_start = 0;
        for (index, line) in unit.text().split('\n').enumerate() {
            let chars: Vec<char> = line.chars().collect();
            let content_end = content_end(&chars);
            let blank_start = blank_start(&chars, content_end);
            if blank_start < content_end {
                found.push(self.blank_run(index + 1, line_start, blank_start, content_end));
            }
            line_start += chars.len() + 1;
        }
        found
    }
}

impl TrailingWhitespaceCheck {
    fn blank_run(&self, line: usize, line_start: usize, from: usize, to: usize) -> RuleMatch {
        let column = from + 1;
        let span = Span::new(
            line,
            column,
            line,
            column + to - from,
            line_start + from,
            line_start + to,
        )
        .unwrap_or(Span::NOWHERE);
        RuleMatch::at(span, self.message.clone())
    }
}

fn content_end(line: &[char]) -> usize {
    if line.last() == Some(&'\r') {
        line.len() - 1
    } else {
        line.len()
    }
}

fn blank_start(line: &[char], content_end: usize) -> usize {
    let mut start = content_end;
    while start > 0 && matches!(line[start - 1], ' ' | '\t') {
        start -= 1;
    }
    start
}

/// Reports the first tab of each line that lies between tokens, as detekt's `NoTabs` does: a tab
/// inside a string, a raw string or a comment is part of that token and is not reported.
pub struct NoTabsCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for NoTabsCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let covered: Vec<(usize, usize)> = tokens(root)
            .into_iter()
            .map(|t| (t.span.start_offset(), t.span.end_offset()))
            .collect();
        let inside_token = |offset: usize| {
            let at = covered.partition_point(|&(start, _)| start <= offset);
            at.checked_sub(1).is_some_and(|i| offset < covered[i].1)
        };
        let mut found = Vec::new();
        let (mut line, mut line_start, mut reported) = (1, 0, 0);
        for (offset, c) in unit.text().chars().enumerate() {
            if c == '\n' {
                line += 1;
                line_start = offset + 1;
            } else if c == '\t' && reported != line && !inside_token(offset) {
                reported = line;
                found.push(self.tab_at(line, offset - line_start + 1, offset));
            }
        }
        found
    }
}

impl NoTabsCheck {
    fn tab_at(&self, line: usize, column: usize, offset: usize) -> RuleMatch {
        let span = Span::new(line, column, line, column + 1, offset, offset + 1)
            .unwrap_or(Span::NOWHERE);
        RuleMatch::at(span, self.message.clone())
    }
}

/// Reports the first line that ends in a carriage return before its line feed. The finding covers
/// the carriage return.
pub struct LineEndingCheck {
    /// The message of the finding.
    pub message: String,
}

impl RuleCheck for LineEndingCheck {
    fn matches(&self, _root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let text = unit.text();
        let Some(at) = text.find("\r\n") else {
            return Vec::new();
        };
        let before = &text[..at];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
        let offset = before.chars().count();
        let span = Span::new(line, column, line, column + 1, offset, offset + 1).unwrap_or(Span::NOWHERE);
        vec![RuleMatch::at(span, self.message.clone())]
    }
}
