//! Reports each line longer than a limit, tabs expanded to a tab width.
use super::RuleCheck;
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleMatch;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

/// The check: `{value}` in the message is the length of the line.
pub struct LineLengthCheck {
    /// The longest line allowed, in columns.
    pub max: usize,
    /// The columns of a tab stop.
    pub tab_width: usize,
    /// Lines this pattern finds are not measured.
    pub ignore: JavaRegex,
    /// The message, `{max}` already filled.
    pub message: String,
}

/// The length in UTF-16 units, as 0.12.x measured it, with tabs expanded.
fn expanded_length(line: &str, tab: usize) -> usize {
    line.chars().fold(0, |column, c| if c == '\t' { column + tab - column % tab } else { column + c.len_utf16() })
}

/// The lines of `source` with their byte offsets, split at `\r\n`, `\n` or a lone `\r`.
fn lines(source: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let (mut start, mut index) = (0, 0);
    let bytes = source.as_bytes();
    while index < bytes.len() {
        match bytes[index] {
            b'\n' => {
                found.push((start, &source[start..index]));
                start = index + 1;
            }
            b'\r' => {
                found.push((start, &source[start..index]));
                if bytes.get(index + 1) == Some(&b'\n') {
                    index += 1;
                }
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    found.push((start, &source[start..]));
    found
}

impl RuleCheck for LineLengthCheck {
    fn matches(&self, _root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source = unit.text();
        let mut found = Vec::new();
        for (start, line) in lines(source) {
            let length = expanded_length(line, self.tab_width);
            if length > self.max
                && !self.ignore.is_match(line)
                && let Ok(span) = Span::from_byte_range(source, start..start + line.len())
            {
                found.push(RuleMatch::at(span, self.message.replace("{value}", &length.to_string())));
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    #[test]
    fn a_long_line_is_reported_with_its_length_and_tabs_expand_to_the_next_stop() {
        let check = LineLengthCheck { max: 4, tab_width: 4, ignore: JavaRegex::new("^skip").unwrap(), message: "{value}>4".to_owned() };
        let unit = SourceUnit::new("a.txt", AnalysisLanguage::Python, "abcd\nabcde\n\tab\nskip this one\n").unwrap();
        let found: Vec<(usize, String)> = check.matches(&SyntaxNode::leaf("x", Span::NOWHERE), &unit).into_iter().map(|m| (m.span.unwrap().start_line(), m.message)).collect();
        assert_eq!(found, [(2, "5>4".to_owned()), (3, "6>4".to_owned())]);
        assert_eq!(expanded_length("a\tb", 4), 5);
        assert_eq!(expanded_length("a\u{1F600}", 4), 3);
        assert_eq!(lines("a\rb\r\nc\nd"), [(0, "a"), (2, "b"), (5, "c"), (7, "d")]);
    }
}
