//! One state of the parse text and its tree, and the parses that make the next one.

use super::edited::EditedText;
use super::{Applied, Edit, Failure, Grammar, Repaired};
use std::ops::ControlFlow;
use tree_sitter::{ParseOptions, ParseState, Parser, Point, Tree};

/// An edited parse text and what its tree says in the offsets of the source.
#[derive(Clone)]
pub(super) struct Attempt {
    pub(super) edited: EditedText,
    /// The tree of the edited text with the insertions deleted: the offsets of the source.
    pub(super) tree: Tree,
    /// Where `tree` fails, as the grammar says.
    pub(super) failure: Option<Failure>,
}

impl Attempt {
    /// The first parse of `text`.
    pub(super) fn of(text: String, tree: Tree) -> Self {
        Self { edited: EditedText::of(text, tree.clone()), tree, failure: None }
    }

    /// Reads where the tree fails, as the grammar says.
    pub(super) fn judge<G: Grammar>(&mut self, grammar: &G, parser: &mut Parser, tokens: &G::Tokens) {
        let parsed = self.edited.parse_text();
        self.failure = grammar.failure(parser, &self.tree, tokens, &parsed);
    }

    /// The text with `edits`, parsed from this tree; the failure is left to the caller.
    pub(super) fn with(&self, parser: &mut Parser, edits: &[Edit]) -> Option<Self> {
        let mut next = self.clone();
        next.edited.apply(edits);
        next.parse_from_edited(parser)?;
        Some(next)
    }

    /// The text with `edits` undone, `original` being the text before any repair; parsed from this
    /// tree, the failure left to the caller.
    pub(super) fn without(&self, parser: &mut Parser, edits: &[Edit], original: &str) -> Option<Self> {
        let mut next = self.clone();
        next.edited.undo(edits, original);
        next.parse_from_edited(parser)?;
        Some(next)
    }

    /// Whether the last parse had no error at all, tolerated ones included.
    pub(super) fn has_no_error(&self) -> bool {
        !self.tree.root_node().has_error()
    }

    /// Parses the edited text, stopping at the first error; the tree is taken only when it has
    /// none.
    pub(super) fn parse_clean(&mut self, parser: &mut Parser) -> bool {
        let bytes = self.edited.whole.as_bytes();
        let mut read = |at: usize, _: Point| bytes.get(at..).unwrap_or_default();
        let mut progress = |state: &ParseState| {
            if state.has_error() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        };
        let options = ParseOptions::new().progress_callback(&mut progress);
        let tree = parser.parse_with_options(&mut read, Some(&self.edited.parsed), Some(options));
        if tree.is_none() {
            // The next parse must not resume the one that was stopped.
            parser.reset();
        }
        let Some(tree) = tree.filter(|tree| !tree.root_node().has_error()) else {
            return false;
        };
        self.edited.parsed = tree;
        true
    }

    /// Parses the edited text from the tree of the last one.
    pub(super) fn parse_from_edited(&mut self, parser: &mut Parser) -> Option<()> {
        self.edited.parsed = parser.parse(&self.edited.whole, Some(&self.edited.parsed))?;
        self.tree = self.edited.insertions.deleted_from(&self.edited.parsed, &self.edited.text);
        Some(())
    }

    /// The same text parsed from nothing, as a parse of an edited tree can differ around errors.
    pub(super) fn reparsed(mut self, parser: &mut Parser) -> Option<Self> {
        self.edited.parsed = parser.parse(&self.edited.whole, None)?;
        self.tree = self.edited.insertions.deleted_from(&self.edited.parsed, &self.edited.text);
        Some(self)
    }

    pub(super) fn into_repaired(self, applied: Vec<Applied>) -> Repaired {
        Repaired { tree: self.tree, text: self.edited.text, applied, failure: self.failure }
    }
}
