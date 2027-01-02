//! The files a unit depends on, as a check reads them. What a file holds is sealed: the only ways
//! to it are the methods of `sealed`, and each notes what it hands out, so that verify mode can
//! compare it with the key of the unit (see [`crate::domain::reads`]).

use crate::domain::reads::ReadLog;
use sealed::{Content, Held};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{FileSummarizer, LanguageFrontend};

/// A file a unit depends on, which parses its syntax tree again when a check reads it.
pub struct RelatedFile {
    path: String,
    content: Content,
}

impl RelatedFile {
    /// The file `unit`, which `frontend` has parsed before.
    #[must_use]
    pub fn new(unit: SourceUnit, frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self { path: unit.path().to_owned(), content: Content::new(unit, frontend) }
    }

    /// The same file, whose declared names `summarizer` reads (see [`RelatedFiles::declared_names`]).
    #[must_use]
    pub fn declaring(mut self, summarizer: Arc<dyn FileSummarizer>) -> Self {
        self.content.declare_with(summarizer);
        self
    }
}

impl std::fmt::Debug for RelatedFile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("RelatedFile").field("unit", &self.path).finish_non_exhaustive()
    }
}

mod sealed;

/// How far a moved node is from its line, column and offset: each is scaled and shifted, so that
/// distances change too.
#[cfg(any(test, feature = "verify-shared"))]
const MOVED_LINE: (usize, usize) = (5, 1000);
#[cfg(any(test, feature = "verify-shared"))]
const MOVED_COLUMN: (usize, usize) = (2, 7);
#[cfg(any(test, feature = "verify-shared"))]
const MOVED_OFFSET: (usize, usize) = (3, 100_000);

/// Verify mode: moves every node under `node` to another line, column and offset.
///
/// It keeps which comes before which and which are equal. A key holds no place of a related file,
/// so a check must give the same over such a tree.
#[cfg(any(test, feature = "verify-shared"))]
fn move_places(node: &mut SyntaxNode) {
    use ward_analysis_api::domain::ir::Span;
    let span = node.span;
    let to = |at: usize, (scale, shift): (usize, usize)| at * scale + shift;
    let line = |at| to(at, MOVED_LINE);
    let column = |at| to(at, MOVED_COLUMN);
    let offset = |at| to(at, MOVED_OFFSET);
    if span != Span::NOWHERE {
        node.span = Span::new(line(span.start_line()), column(span.start_column()), line(span.end_line()), column(span.end_column()), offset(span.start_offset()), offset(span.end_offset())).unwrap_or(span);
    }
    node.children.iter_mut().for_each(move_places);
}

/// The files one unit depends on, in path order, holding each tree that the unit has read for as
/// long as the views of the unit live.
#[derive(Debug, Clone, Default)]
pub struct RelatedFiles {
    files: Vec<Held>,
    /// Whether a check has asked for a tree, shared by every copy of these files.
    asked: Arc<AtomicBool>,
    log: ReadLog,
}

impl RelatedFiles {
    /// How many files there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether there is no file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The paths of the files, in order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|held| held.path(&self.log))
    }

    /// The language of the file at position `at`.
    ///
    /// # Panics
    ///
    /// When there is no file at `at`.
    #[must_use]
    pub fn language(&self, at: usize) -> AnalysisLanguage {
        self.files[at].language(&self.log)
    }

    /// The names that the text of the file at `at` declares and its tree does not show.
    ///
    /// Such as those of a `/* global */` comment. The summarizer of its language reads them for the
    /// digest that the keys hold: they are all that a check may read of the text.
    ///
    /// # Panics
    ///
    /// When there is no file at `at`.
    #[must_use]
    pub fn declared_names(&self, at: usize) -> BTreeSet<String> {
        self.files[at].declared_names(&self.log)
    }

    /// The files, in path order, with their texts. No key holds the text of a related file, so
    /// verify mode fails a check of a unit that reads one: read [`Self::paths`] or [`Self::tree`].
    pub fn units(&self) -> impl Iterator<Item = &SourceUnit> {
        self.files.iter().map(|held| held.unit(&self.log))
    }

    /// The tree of the file at position `at`: the one way to a tree of a related file, which
    /// records that the unit reads trees, so that its outcome is cached under them too.
    ///
    /// # Panics
    ///
    /// When there is no file at `at`.
    #[must_use]
    pub fn tree(&self, at: usize) -> &SyntaxNode {
        self.asked.store(true, Ordering::Relaxed);
        self.files[at].tree(&self.log)
    }

    /// Whether a check has asked for the tree of one of these files.
    #[must_use]
    pub(crate) fn read_a_tree(&self) -> bool {
        self.asked.load(Ordering::Relaxed)
    }

    /// These files, noting what is read of them in `log`.
    #[must_use]
    pub(crate) fn logged(mut self, log: &ReadLog) -> Self {
        self.log = log.clone();
        self
    }

    /// Verify mode: these files with the places of their trees moved (see `move_places`).
    #[cfg(any(test, feature = "verify-shared"))]
    #[must_use]
    pub(crate) fn moved(&self) -> Self {
        Self { files: self.files.iter().map(Held::moved).collect(), asked: Arc::default(), log: ReadLog::default() }
    }
}

impl FromIterator<Arc<RelatedFile>> for RelatedFiles {
    fn from_iter<I: IntoIterator<Item = Arc<RelatedFile>>>(files: I) -> Self {
        Self { files: files.into_iter().map(Held::new).collect(), asked: Arc::default(), log: ReadLog::default() }
    }
}

#[cfg(test)]
mod tests;
