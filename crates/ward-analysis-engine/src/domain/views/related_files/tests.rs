use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::ParseResult;

/// Counts the files it parses.
#[derive(Default)]
struct Counting(AtomicUsize);

impl LanguageFrontend for Counting {
    fn parse(&self, _: &SourceUnit) -> ParseResult {
        self.0.fetch_add(1, Ordering::Relaxed);
        ParseResult { tree: SyntaxNode::leaf("program", Span::NOWHERE), diagnostics: Vec::new() }
    }
}

fn related() -> (Arc<Counting>, Arc<RelatedFile>) {
    let frontend = Arc::new(Counting::default());
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, "").expect("unit");
    let file = Arc::new(RelatedFile::new(unit, frontend.clone()));
    (frontend, file)
}

fn view(file: &Arc<RelatedFile>) -> RelatedFiles {
    std::iter::once(file.clone()).collect()
}

#[test]
fn a_tree_that_one_copy_of_the_files_reads_is_recorded_for_all_of_them() {
    let files = view(&related().1);
    let copy = files.clone();
    assert!(!files.read_a_tree(), "naming the files reads no tree");
    assert_eq!(files.paths().count(), 1);
    assert!(!files.read_a_tree());
    assert_eq!(*copy.tree(0), SyntaxNode::leaf("program", Span::NOWHERE));
    assert!(files.read_a_tree());
}

#[test]
fn a_tree_is_not_parsed_until_it_is_read() {
    let (frontend, file) = related();
    let files = view(&file);
    assert_eq!((files.len(), files.paths().count()), (1, 1));
    assert_eq!(frontend.0.load(Ordering::Relaxed), 0);
    assert_eq!(files.tree(0).kind, "program");
    assert_eq!(frontend.0.load(Ordering::Relaxed), 1);
}

#[test]
fn a_tree_is_parsed_once_while_a_reader_holds_it() {
    let (frontend, file) = related();
    let (first, second) = (view(&file), view(&file));
    assert!(std::ptr::eq(first.tree(0), second.tree(0)), "two units share one tree");
    assert!(std::ptr::eq(first.tree(0), first.tree(0)));
    drop(first);
    assert_eq!(view(&file).tree(0).kind, "program", "the second reader still holds it");
    assert_eq!(frontend.0.load(Ordering::Relaxed), 1);
}

#[test]
fn a_tree_is_dropped_after_its_last_reader_and_parsed_again_for_the_next() {
    let (frontend, file) = related();
    let files = view(&file);
    let held = Arc::downgrade(&file.content.held_tree());
    assert!(held.upgrade().is_none(), "nothing keeps a tree that no unit holds");
    assert_eq!(files.tree(0).kind, "program");
    let held = Arc::downgrade(&file.content.held_tree());
    drop(files);
    assert!(held.upgrade().is_none());
    assert_eq!(view(&file).tree(0).kind, "program");
    assert_eq!(frontend.0.load(Ordering::Relaxed), 3);
}
