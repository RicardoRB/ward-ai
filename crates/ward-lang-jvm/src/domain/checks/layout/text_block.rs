//! A text block in the Google style: the opening quotes start their line and the closing quotes
//! sit on a line of their own. The indentation of the content is not checked.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_engine::domain::check::{text, visits};

const QUOTES: &str = "\"\"\"";
const OPENING: &str = "the opening quotes must start a line";
const CLOSING: &str = "the closing quotes must be on their own line";

/// The finder of the `text-block-google-style-formatting` check; `{value}` says what is wrong.
pub fn text_block_format() -> FindBoxed {
    Box::new(|root, unit| {
        let lines: Vec<&str> = unit.text().split('\n').collect();
        let mut hits = Vec::new();
        for visit in visits(root, &|kind| kind == "TEXT_BLOCK") {
            let span = visit.node.span;
            if !starts_line(&lines, &span) {
                hits.push(Hit::with(span, OPENING));
            }
            if let Some(closing) = closing(span, &text(visit.node)) {
                hits.push(Hit::with(closing, CLOSING));
            }
        }
        hits
    })
}

/// Whether only blanks precede the block on its line; unknown text counts as yes.
fn starts_line(lines: &[&str], span: &Span) -> bool {
    lines.get(span.start_line() - 1).is_none_or(|line| {
        line.chars()
            .take(span.start_column() - 1)
            .all(char::is_whitespace)
    })
}

/// The span of the closing quotes when other text shares their line.
fn closing(block: Span, written: &str) -> Option<Span> {
    let chars: Vec<char> = written.chars().collect();
    let last_break = chars.iter().rposition(|c| *c == '\n')?;
    let quotes = rfind_quotes(&chars)?;
    if quotes < last_break || chars[last_break + 1..quotes].iter().all(|c| c.is_whitespace()) {
        return None;
    }
    let lines = chars[..quotes].iter().filter(|c| **c == '\n').count();
    let column = quotes - last_break;
    let line = block.start_line() + lines;
    let start = block.start_offset() + quotes;
    Span::new(line, column, line, column + QUOTES.len(), start, start + QUOTES.len()).ok()
}

fn rfind_quotes(chars: &[char]) -> Option<usize> {
    let quotes: Vec<char> = QUOTES.chars().collect();
    (0..=chars.len().checked_sub(quotes.len())?)
        .rev()
        .find(|at| chars[*at..*at + quotes.len()] == quotes[..])
}
