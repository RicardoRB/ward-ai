//! The repair loop of the tree-sitter parsers: valid code that a grammar rejects or reads wrongly
//! is written so that it reads it, without moving any byte of the source.
//!
//! Each language gives its [`Grammar`] and two lists of [`Repair`]s, both on the tokens of a lexer,
//! which an error elsewhere does not change. A *rewrite* is for a form the grammar reads wrongly
//! without an error: it is applied before the first parse, at every place the form stands. A
//! *repair* is for a form the grammar rejects: it is tried only near the first error, and its edits
//! stay only when the error is gone or further on.

mod attempt;
mod batch;
#[cfg(test)]
pub(crate) mod checks;
mod search;
#[cfg(test)]
mod tests;

use attempt::Attempt;
use std::ops::Range;
use tree_sitter::{Language, Parser, Tree};

/// One change of the parse text, in the byte offsets of the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    /// The bytes that are overwritten; empty for an insertion.
    pub(crate) range: Range<usize>,
    /// What stands there: as long as `range` for an overwrite. An insertion adds a sign the source
    /// has no room for, and the tree is edited as if it were deleted again.
    pub(crate) replacement: String,
}

impl Edit {
    /// Whether this edit adds text instead of overwriting it.
    fn inserts(&self) -> bool {
        self.range.is_empty()
    }
}

/// One form that a parser reads only by repairing its parse text (see
/// [`crate::infrastructure::repair_examples`]).
#[derive(Clone, Copy, Debug)]
pub struct RepairExample {
    pub language: &'static str,
    pub repair: &'static str,
    /// A whole file that holds the form.
    pub text: &'static str,
}

/// The tokens a language reads its repairs from.
pub(crate) trait Tokens {
    /// How many tokens there are.
    fn count(&self) -> usize;
    /// The byte where token `index` starts; the starts grow with the index.
    fn start(&self, index: usize) -> usize;
}

/// One form that needs a change of the parse text.
pub(crate) struct Repair<T> {
    /// The name, unique among the repairs and rewrites of its language.
    pub(crate) name: &'static str,
    /// A file that the parser reads only with this repair.
    pub(crate) example: &'static str,
    /// All the edits of the form that stands at a token, none when no such form stands there.
    pub(crate) edits: fn(&T, usize) -> Vec<Edit>,
}

/// The two lists of one language.
pub(crate) struct Lists<'a, T> {
    /// What the grammar reads wrongly without an error.
    pub(crate) rewrites: &'a [Repair<T>],
    /// What the grammar rejects.
    pub(crate) repairs: &'a [Repair<T>],
}

/// Where a parse fails. A repair helps when the new failure is greater than the old one: the first
/// error starts later, or is longer where it starts at the same byte, or the rejected token moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Failure {
    /// The byte where the first error that counts starts.
    pub(crate) start: usize,
    /// The byte where it ends.
    pub(crate) end: usize,
    /// The byte of the first token that is not accepted: the one that is reported.
    pub(crate) rejected: usize,
}

/// What the loop needs to know of a language.
pub(crate) trait Grammar {
    /// Its token view.
    type Tokens: Tokens;

    /// The name in diagnostics and test failures.
    fn name(&self) -> &'static str;
    /// The tree-sitter grammar.
    fn language(&self) -> Language;
    /// The tokens of a text.
    fn lex(&self, text: &str) -> Self::Tokens;
    /// Whether a rewrite can stand in `text`: a cheap look that spares lexing most files.
    fn may_rewrite(&self, text: &str) -> bool;
    /// The first error of `tree` that counts, none when the file is read. The `parser` is for a
    /// language that reads the place from the parse log.
    fn failure(&self, parser: &mut Parser, tree: &Tree, tokens: &Self::Tokens, text: &str) -> Option<Failure>;
}

/// The edits of one repair that were kept.
pub(crate) struct Applied {
    pub(crate) name: &'static str,
    pub(crate) edits: Vec<Edit>,
}

/// The outcome of a parse.
pub(crate) struct Repaired {
    /// The tree, with the offsets of the source.
    pub(crate) tree: Tree,
    /// The text the tree was parsed from, without its insertions: as long as the source.
    pub(crate) text: String,
    /// The repairs that were kept; rewrites are not listed.
    pub(crate) applied: Vec<Applied>,
    /// Where the file still fails.
    pub(crate) failure: Option<Failure>,
}

/// Parses `text`, rewritten and repaired where the grammar needs it. None when the grammar cannot
/// be loaded.
pub(crate) fn parse<G: Grammar>(grammar: &G, lists: &Lists<G::Tokens>, text: String) -> Option<Repaired> {
    let length = text.len();
    let mut parser = Parser::new();
    parser.set_language(&grammar.language()).ok()?;
    let text = rewrite(grammar, lists.rewrites, text);
    let tree = parser.parse(&text, None)?;
    if !tree.root_node().has_error() {
        return Some(Repaired { tree, text, applied: Vec::new(), failure: None });
    }
    let tokens = grammar.lex(&text);
    let mut attempt = Attempt::of(text, tree);
    attempt.failure = grammar.failure(&mut parser, &attempt.tree, &tokens, &attempt.text);
    if attempt.failure.is_none() || lists.repairs.is_empty() {
        return Some(attempt.into_repaired(Vec::new()));
    }
    let repaired = search::run(grammar, lists.repairs, &mut parser, &tokens, attempt)?;
    debug_assert_eq!(repaired.text.len(), length, "a repair keeps every byte of the source in place");
    Some(repaired)
}

/// `text` with every rewrite applied at every place it stands.
fn rewrite<G: Grammar>(grammar: &G, rewrites: &[Repair<G::Tokens>], text: String) -> String {
    if rewrites.is_empty() || !grammar.may_rewrite(&text) {
        return text;
    }
    let tokens = grammar.lex(&text);
    let mut out = text;
    for index in 0..tokens.count() {
        for repair in rewrites {
            for edit in (repair.edits)(&tokens, index) {
                overwrite(&mut out, &edit);
            }
        }
    }
    out
}

/// Writes an edit that keeps the length into `text`.
pub(crate) fn overwrite(text: &mut String, edit: &Edit) {
    let fits = edit.range.len() == edit.replacement.len()
        && text.is_char_boundary(edit.range.start)
        && text.is_char_boundary(edit.range.end);
    if fits {
        text.replace_range(edit.range.clone(), &edit.replacement);
    }
}
