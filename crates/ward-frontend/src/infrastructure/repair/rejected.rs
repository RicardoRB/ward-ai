//! The first token tree-sitter could not accept. Its `ERROR` node starts at the construct it gave
//! up on, often some tokens before the one that broke it and sometimes at the start of the file, so
//! the place is read from the parse log: the furthest version that detected an error before error
//! recovery began. The parse stops there, as nothing after it is read. It is for the grammars
//! with `//` and `/* */` comments.

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tree_sitter::{InputEdit, Node, ParseOptions, ParseState, Parser, Point, Tree};

#[derive(Default)]
struct Trace {
    /// Where the version being processed stands.
    at: (usize, usize),
    rejected: Option<(usize, usize)>,
}

impl Trace {
    fn read(&mut self, message: &str) {
        if message.starts_with("process ") {
            let field = |name: &str| message.split(name).nth(1).and_then(|rest| rest.split(',').next()?.parse().ok()).unwrap_or(0);
            self.at = (field("row:"), field("col:"));
        } else if message.starts_with("detect_error") {
            self.rejected = self.rejected.max(Some(self.at));
        }
    }
}

/// The byte of `text` where the token starts that no version of the parser accepted; the end of
/// the text when it ran out of tokens.
pub(crate) fn rejected_at(parser: &mut Parser, text: &str, tree: &Tree) -> usize {
    let trace = Arc::new(Mutex::new(Trace::default()));
    let recovering = Arc::new(AtomicBool::new(false));
    let (seen, stop) = (Arc::clone(&trace), Arc::clone(&recovering));
    parser.set_logger(Some(Box::new(move |_, message| {
        if message.starts_with("resume ") {
            stop.store(true, Ordering::Relaxed);
        } else if !stop.load(Ordering::Relaxed)
            && let Ok(mut trace) = seen.lock()
        {
            trace.read(message);
        }
    })));
    parse_until(parser, text, &errors_changed(tree), &recovering);
    parser.set_logger(None);
    parser.reset();
    let (row, column) = trace.lock().ok().and_then(|trace| trace.rejected).unwrap_or_default();
    let line: usize = text.split_inclusive('\n').take(row).map(str::len).sum();
    let at = skip_trivia(text, (line + column).min(text.len()));
    // At the end of the file the last character is named, not the line after it.
    if at == text.len() { text.trim_end().char_indices().next_back().map_or(0, |(last, _)| last) } else { at }
}

/// `tree` with each of its errors marked as changed, so a parse that starts from it reads them again
/// and takes over every other part, which costs far less than a parse from nothing.
fn errors_changed(tree: &Tree) -> Tree {
    let mut changed = tree.clone();
    let mut cursor = tree.walk();
    let mut pending = vec![tree.root_node()];
    while let Some(node) = pending.pop() {
        if node.is_error() || node.is_missing() {
            mark(&mut changed, node);
        } else if node.has_error() {
            let first = pending.len();
            pending.extend(node.children(&mut cursor));
            // A token that is missing inside a node can have no node of its own.
            if !pending[first..].iter().any(Node::has_error) {
                mark(&mut changed, node);
            }
        }
    }
    changed
}

/// Marks the bytes of `node` as changed.
fn mark(tree: &mut Tree, node: Node) {
    tree.edit(&InputEdit {
        start_byte: node.start_byte(),
        old_end_byte: node.end_byte(),
        new_end_byte: node.end_byte(),
        start_position: node.start_position(),
        old_end_position: node.end_position(),
        new_end_position: node.end_position(),
    });
}

/// Parses `text` until `stop` is set.
fn parse_until(parser: &mut Parser, text: &str, tree: &Tree, stop: &AtomicBool) {
    let bytes = text.as_bytes();
    let mut read = |at: usize, _: Point| bytes.get(at..).unwrap_or_default();
    let mut progress = |_: &ParseState| {
        if stop.load(Ordering::Relaxed) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    };
    let options = ParseOptions::new().progress_callback(&mut progress);
    drop(parser.parse_with_options(&mut read, Some(tree), Some(options)));
}

/// The first byte from `at` that is neither white space nor part of a comment.
pub(crate) fn skip_trivia(text: &str, mut at: usize) -> usize {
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
