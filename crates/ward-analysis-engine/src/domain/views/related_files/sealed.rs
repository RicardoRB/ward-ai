//! The text, the parser and the trees of a related file, private to this module: its methods are
//! the only ways to them, and each notes what it hands out.

use super::RelatedFile;
use crate::domain::reads::ReadLog;
use crate::domain::views::without_comments;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{FileSummarizer, LanguageFrontend};

/// The text of a related file and what parses it.
pub(super) struct Content {
    unit: SourceUnit,
    frontend: Arc<dyn LanguageFrontend>,
    summarizer: Option<Arc<dyn FileSummarizer>>,
    /// The tree while a unit reads it, so that units analysed at the same time share it.
    tree: Mutex<Weak<SyntaxNode>>,
}

impl Content {
    pub(super) fn new(unit: SourceUnit, frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self { unit, frontend, summarizer: None, tree: Mutex::new(Weak::new()) }
    }

    pub(super) fn declare_with(&mut self, summarizer: Arc<dyn FileSummarizer>) {
        self.summarizer = Some(summarizer);
    }

    /// The tree that a reader still holds, else the file parsed again. It goes with its last
    /// reader.
    fn tree(&self) -> Arc<SyntaxNode> {
        let mut held = self.tree.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tree) = held.upgrade() {
            return tree;
        }
        log::debug!("event=related-tree-parsed file={}", self.unit.path());
        let tree = Arc::new(self.parsed());
        *held = Arc::downgrade(&tree);
        tree
    }

    fn parsed(&self) -> SyntaxNode {
        let mut parsed = self.frontend.parse(&self.unit).tree;
        without_comments(&mut parsed);
        parsed
    }

    #[cfg(test)]
    pub(super) fn held_tree(&self) -> Arc<SyntaxNode> {
        self.tree()
    }
}

/// A related file and the tree that the unit holds of it, once read.
#[derive(Debug, Clone)]
pub(super) struct Held {
    file: Arc<RelatedFile>,
    tree: OnceCell<Arc<SyntaxNode>>,
}

impl Held {
    pub(super) fn new(file: Arc<RelatedFile>) -> Self {
        Self { file, tree: OnceCell::new() }
    }

    pub(super) fn path(&self, log: &ReadLog) -> &str {
        log.path(&self.file.path);
        &self.file.path
    }

    pub(super) fn unit(&self, log: &ReadLog) -> &SourceUnit {
        log.text(&self.file.path);
        &self.file.content.unit
    }

    pub(super) fn language(&self, log: &ReadLog) -> AnalysisLanguage {
        // The path decides it.
        log.path(&self.file.path);
        self.file.content.unit.language()
    }

    pub(super) fn declared_names(&self, log: &ReadLog) -> BTreeSet<String> {
        let content = &self.file.content;
        let found = content.summarizer.as_ref().map(|summarizer| summarizer.declared_names(&content.unit)).unwrap_or_default();
        log.declared_names(&self.file.path);
        found
    }

    pub(super) fn tree(&self, log: &ReadLog) -> &SyntaxNode {
        let tree = self.tree.get_or_init(|| self.file.content.tree());
        log.tree(&self.file.path, tree);
        tree
    }

    /// Verify mode: the same file, whose tree has its nodes at other places, in the same order.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn moved(&self) -> Self {
        let mut tree = self.file.content.parsed();
        super::move_places(&mut tree);
        Self { file: Arc::clone(&self.file), tree: OnceCell::from(Arc::new(tree)) }
    }
}
