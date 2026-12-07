//! A text block in the Google style: the opening quotes start their line and the closing quotes
//! sit on a line of their own. The indentation of the content is not checked.
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_engine::domain::check::{text, visits};

const QUOTES: &str = "\"\"\"";
const OPENING: &str = "the opening quotes must start a line";
const CLOSING: &str = "the closing quotes must be on their own line";

/// The finder of the `text-block-google-style-formatting` check; `{value}` says what is wrong.
pub fn text_block_format() -> FindBoxed {
    Box::new(|root, unit| {
        let units: Vec<u16> = unit.text().encode_utf16().collect();
        let mut hits = Vec::new();
        for visit in visits(root, &|kind| kind == "TEXT_BLOCK") {
            let span = visit.node.span;
            if !starts_line(&units, &span) {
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
///
/// 0.12.x counted the span offset in code points but indexed the UTF-16 text with it, so a
/// supplementary character (an emoji) earlier in the file moved the line it looked at. The same
/// indexing is kept so that the two versions agree on every file.
fn starts_line(units: &[u16], span: &Span) -> bool {
    let offset = span.start_offset();
    if units.is_empty() || offset > units.len() {
        return true;
    }
    let line_start = units[..offset].iter().rposition(|u| *u == u16::from(b'\n')).map_or(0, |at| at + 1);
    units[line_start..offset]
        .iter()
        .all(|u| char::from_u32(u32::from(*u)).is_some_and(char::is_whitespace))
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
