//! What a check reads of the files around its unit, noted where every such read passes: the
//! accessors of the related files, the related graphs and the project-wide answers of the scopes.
//! Verify mode compares each read with what the key of the unit holds (see
//! `application/rule/related_reads.rs`). Without verify mode the log holds nothing and noting a read
//! does nothing.

use std::sync::Arc;
#[cfg(any(test, feature = "verify-shared"))]
use std::sync::{Mutex, PoisonError};
use ward_analysis_api::domain::ir::SyntaxNode;

/// One thing a check read of a file that is not its unit.
#[cfg(any(test, feature = "verify-shared"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadItem {
    /// Its path.
    Path,
    /// Its text.
    Text,
    /// The names that its text declares and its tree does not show.
    DeclaredNames,
    /// Its syntax tree, as handed to the check.
    Tree(Arc<SyntaxNode>),
    /// The control-flow graphs of the files around the unit; `file` is empty, as they are handed
    /// out together.
    Graphs,
    /// The base classes of the classes of the project.
    ProjectClassBases,
    /// The module names the directories of the project offer.
    ProjectModules,
}

#[cfg(any(test, feature = "verify-shared"))]
impl ReadItem {
    /// What was read, as a failure names it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Text => "text",
            Self::DeclaredNames => "declared names",
            Self::Tree(_) => "syntax tree",
            Self::Graphs => "control-flow graphs",
            Self::ProjectClassBases => "class bases",
            Self::ProjectModules => "module names",
        }
    }
}

/// A read of `item` from the file at `file`.
#[cfg(any(test, feature = "verify-shared"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedRead {
    /// The path of the file that was read; empty when the read is not of one file.
    pub file: String,
    /// What was read of it.
    pub item: ReadItem,
}

/// The reads of the checks of one unit since they were last taken, shared by every copy of the
/// views that note them.
#[derive(Debug, Clone, Default)]
pub struct ReadLog {
    #[cfg(any(test, feature = "verify-shared"))]
    reads: Arc<Mutex<Vec<RelatedRead>>>,
}

#[cfg(any(test, feature = "verify-shared"))]
impl ReadLog {
    fn note(&self, file: &str, item: ReadItem) {
        let read = RelatedRead { file: file.to_owned(), item };
        let mut reads = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        if !reads.contains(&read) {
            reads.push(read);
        }
    }

    /// The reads noted since the last call.
    #[must_use]
    pub fn take(&self) -> Vec<RelatedRead> {
        std::mem::take(&mut *self.reads.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn path(&self, file: &str) {
        self.note(file, ReadItem::Path);
    }

    pub(crate) fn text(&self, file: &str) {
        self.note(file, ReadItem::Text);
    }

    pub(crate) fn declared_names(&self, file: &str) {
        self.note(file, ReadItem::DeclaredNames);
    }

    pub(crate) fn tree(&self, file: &str, tree: &Arc<SyntaxNode>) {
        self.note(file, ReadItem::Tree(Arc::clone(tree)));
    }

    pub(crate) fn graphs(&self) {
        self.note("", ReadItem::Graphs);
    }

    pub(crate) fn class_bases(&self) {
        self.note("", ReadItem::ProjectClassBases);
    }

    pub(crate) fn modules(&self) {
        self.note("", ReadItem::ProjectModules);
    }
}

#[cfg(not(any(test, feature = "verify-shared")))]
impl ReadLog {
    pub(crate) const fn path(&self, _: &str) {}
    pub(crate) const fn text(&self, _: &str) {}
    pub(crate) const fn declared_names(&self, _: &str) {}
    pub(crate) const fn tree(&self, _: &str, _: &Arc<SyntaxNode>) {}
    pub(crate) const fn graphs(&self) {}
    pub(crate) const fn class_bases(&self) {}
    pub(crate) const fn modules(&self) {}
}
