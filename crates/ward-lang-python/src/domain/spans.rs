//! Computes spans inside a token.

use ward_analysis_api::domain::ir::Span;

/// The span of `from..to` (character indexes) of the token text, inside the token's own span.
#[must_use]
pub fn within(token: &Span, text: &[char], from: usize, to: usize) -> Span {
    let (start_line, start_column) = position(token, text, from);
    let (end_line, end_column) = position(token, text, to);
    Span::new(
        start_line,
        start_column,
        end_line,
        end_column,
        token.start_offset() + from,
        token.start_offset() + to,
    )
    .unwrap_or(*token)
}

/// The line and column of the character at `index` of the token text.
fn position(token: &Span, text: &[char], index: usize) -> (usize, usize) {
    let mut line = token.start_line();
    let mut column = token.start_column();
    for character in text.iter().take(index) {
        if *character == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}
