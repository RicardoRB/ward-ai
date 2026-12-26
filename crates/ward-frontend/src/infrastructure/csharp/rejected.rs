//! The first token tree-sitter could not accept. Its `ERROR` node starts at the construct it gave
//! up on, often some tokens before the one that broke it, so the place is read from the parse log:
//! the furthest version that detected an error before error recovery began.

use std::sync::{Arc, Mutex};
use tree_sitter::Parser;

#[derive(Default)]
struct Trace {
    /// The row and byte column where the version being processed stands.
    at: (usize, usize),
    rejected: Option<(usize, usize)>,
    recovering: bool,
}

impl Trace {
    fn read(&mut self, message: &str) {
        if message.starts_with("process ") {
            let field = |name: &str| message.split(name).nth(1).and_then(|rest| rest.split(',').next()?.parse().ok()).unwrap_or(0);
            self.at = (field("row:"), field("col:"));
        } else if message.starts_with("detect_error") && !self.recovering {
            self.rejected = self.rejected.max(Some(self.at));
        } else if message.starts_with("resume ") {
            self.recovering = true;
        }
    }
}

/// The byte of `text` where the token starts that no version of the parser accepted; the end of
/// the text when it ran out of tokens.
pub(super) fn rejected_at(parser: &mut Parser, text: &str) -> usize {
    let trace = Arc::new(Mutex::new(Trace::default()));
    let seen = Arc::clone(&trace);
    parser.set_logger(Some(Box::new(move |_, message| {
        if let Ok(mut trace) = seen.lock() {
            trace.read(message);
        }
    })));
    drop(parser.parse(text, None));
    parser.set_logger(None);
    let (row, column) = trace.lock().ok().and_then(|trace| trace.rejected).unwrap_or_default();
    let line: usize = text.split_inclusive('\n').take(row).map(str::len).sum();
    let from = (line + column).min(text.len());
    let at = skip_trivia(text, from);
    // At the end of the file the last character is named, not the line after it.
    if at == text.len() { text.trim_end().char_indices().next_back().map_or(0, |(last, _)| last) } else { at }
}

/// The first byte from `at` that is neither white space nor part of a comment.
pub(super) fn skip_trivia(text: &str, mut at: usize) -> usize {
    loop {
        let rest = text.get(at..).unwrap_or_default();
        let trimmed = rest.trim_start();
        at += rest.len() - trimmed.len();
        let comment = if trimmed.starts_with("//") {
            trimmed.find('\n')
        } else if trimmed.starts_with("/*") {
            trimmed.find("*/").map(|end| end + 2)
        } else {
            return at;
        };
        at += comment.unwrap_or(trimmed.len());
    }
}
