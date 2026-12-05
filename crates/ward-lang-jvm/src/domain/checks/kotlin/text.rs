//! The Kotlin checks of the `text` family: they read the file text, not the tree, since the tree
//! drops whitespace.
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
