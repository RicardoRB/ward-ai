use super::*;
use crate::application::rule::partition::Partition;
use crate::application::rule::related::Related;
use crate::application::rule::related::tests::{DeclaresItsFile, Edges, Kept};
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisSeverity, AnalysisFinding, BasicBlock, FindingDetail, Span, SyntaxNode};
use ward_analysis_api::domain::port::{ControlFlowResult, LanguageFrontend, ParseResult, WorkLimit};

impl Kept {
    fn len(&self) -> usize {
        self.0.lock().expect("lock").len()
    }
}

fn span() -> Span {
    Span::new(1, 1, 1, 2, 0, 1).expect("span")
}

fn failure() -> AnalysisFinding {
    let detail = FindingDetail { rule_id: "x".to_owned(), severity: AnalysisSeverity::Error, message: "no".to_owned() };
    AnalysisFinding::new(detail, None, None).expect("finding")
}

/// Gives a diagnostic for a text that says `broken` and panics on one that says `panic`; counts
/// its parses.
#[derive(Default)]
struct Parser(AtomicUsize);

impl LanguageFrontend for Parser {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.fetch_add(1, Ordering::SeqCst);
        assert!(!unit.text().contains("panic"), "the frontend fails");
        let diagnostics = unit.text().contains("broken").then(failure).into_iter().collect();
        ParseResult { tree: SyntaxNode::leaf("x", span()), diagnostics }
    }
}

/// One graph per file, whose lowering reports a failure for a text that says `unlowered`; it adds
/// `project` to the project digest.
struct Lowering(&'static str);

impl ControlFlowLowering for Lowering {
    fn lower(&self, unit: &SourceUnit, _: &SyntaxNode) -> ControlFlowResult {
        let blocks = vec![BasicBlock::plain(0, Vec::new(), Vec::new()), BasicBlock::plain(1, Vec::new(), Vec::new())];
        let graph = ControlFlowGraph::new(format!("{}#run(0)", unit.path()), span(), blocks, 0, 1).expect("graph");
        ControlFlowResult { graphs: vec![graph], failures: unit.text().contains("unlowered").then(failure).into_iter().collect() }
    }

    fn project_digest(&self) -> String {
        self.0.to_owned()
    }
}

struct Run {
    parser: Arc<Parser>,
    cache: Kept,
}

impl Run {
    fn new() -> Self {
        Self { parser: Arc::new(Parser::default()), cache: Kept::default() }
    }

    fn support(&self, project: &'static str) -> (Vec<FrontendSupport>, Vec<DependencySupport>) {
        let frontend = Arc::clone(&self.parser) as Arc<dyn LanguageFrontend>;
        let support = FrontendSupport::new(AnalysisLanguage::Java, frontend).with_flow(Arc::new(Lowering(project)));
        let dependencies = DependencySupport { language: AnalysisLanguage::Java, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(Vec::new())) };
        (vec![support], vec![dependencies])
    }

    /// The related files of `files` read at `release`, with the files parsed and stored.
    fn build(&self, files: &[(&str, &str)], release: &str, project: &'static str) -> (Related, usize, usize) {
        let units: Vec<SourceUnit> = files.iter().map(|(path, text)| unit(path, text)).collect();
        let (frontends, dependencies) = self.support(project);
        let entries = Entries::new(&frontends, &dependencies, Some(Store { cache: &self.cache, release }));
        let loaded: Vec<Loaded> = units.iter().filter_map(|unit| entries.load(unit, false)).collect();
        let work = (loaded.iter().filter(|file| file.parsed).count(), loaded.iter().filter(|file| file.stored).count());
        let related = Related::build(&units, &frontends, (&dependencies, &Partition::default()), &WorkLimit::new(2).expect("limit"), Some(Store { cache: &self.cache, release }), None);
        (related, work.0, work.1)
    }
}

fn unit(path: &str, text: &str) -> SourceUnit {
    SourceUnit::new(path, AnalysisLanguage::Java, text).expect("unit")
}

#[test]
fn an_unchanged_file_is_read_and_an_edited_one_parsed_again() {
    let run = Run::new();
    let files = [("A.java", "class A {}"), ("B.java", "class B {}")];
    let (cold, parsed, stored) = run.build(&files, "1", "");
    assert_eq!((parsed, stored), (2, 2));
    let (warm, parsed, stored) = run.build(&files, "1", "");
    assert_eq!((parsed, stored), (0, 0));
    assert_eq!(warm.graphs, cold.graphs);
    assert_eq!(run.build(&[files[0], ("B.java", "class B { }")], "1", "").1, 1);
}

#[test]
fn another_release_language_path_text_or_project_digest_misses() {
    let run = Run::new();
    let key = |release: &str, path: &str, language, text: &str, project: &str| flow_key(release, &SourceUnit::new(path, language, text).expect("unit"), project);
    let base = key("1", "A.java", AnalysisLanguage::Java, "x", "");
    assert_eq!(key("1", "A.java", AnalysisLanguage::Java, "x", ""), base);
    for other in [
        key("2", "A.java", AnalysisLanguage::Java, "x", ""),
        key("1", "B.java", AnalysisLanguage::Java, "x", ""),
        key("1", "A.java", AnalysisLanguage::Kotlin, "x", ""),
        key("1", "A.java", AnalysisLanguage::Java, "y", ""),
        key("1", "A.java", AnalysisLanguage::Java, "x", "enum"),
    ] {
        assert_ne!(other, base);
    }
    let files = [("A.java", "class A {}")];
    assert_eq!(run.build(&files, "1", "").1, 1);
    assert_eq!(run.build(&files, "1", "enum").1, 1, "the project adds to the lowering");
    assert_eq!(run.build(&files, "2", "").1, 1, "another release");
    assert_eq!(run.build(&files, "1", "").1, 0);
}

#[test]
fn a_file_that_fails_gets_no_entry_and_is_built_again_unless_it_does_not_parse() {
    // The text, its graphs, whether the frontend panics, and the marks and parses of the second run.
    for (text, graphs, panicked, marks, again) in [("broken", 0, false, 1, 0), ("panic", 0, true, 0, 1), ("unlowered", 1, false, 1, 1)] {
        let run = Run::new();
        for (parses, round) in [(1, "first"), (again, "second")] {
            let (related, parsed, stored) = run.build(&[("A.java", text)], "1", "");
            assert_eq!((parsed, stored, run.cache.len()), (parses, 0, marks), "{text}: {round} run");
            assert_eq!(related.graphs[0].len(), graphs, "{text}: the graphs a run reads are as before");
            assert_eq!(related.unparsed, if panicked { vec!["A.java".to_owned()] } else { Vec::new() }, "{text}");
        }
    }
}

#[test]
fn a_file_that_does_not_parse_is_parsed_once_and_again_after_an_edit() {
    let run = Run::new();
    let parses = || run.parser.0.load(Ordering::SeqCst);
    for _ in 0..3 {
        run.build(&[("A.java", "broken")], "1", "");
    }
    // The check of the stored entries parses a marked file again, in the builds of a test alone.
    let checks = parses() - 1;
    assert_eq!(run.build(&[("A.java", "broken")], "1", "").1, 0);
    assert!(checks >= 2, "{checks}");
    assert_eq!(run.build(&[("A.java", "class A {}")], "1", "").2, 1, "the fixed file is read and stored");
}

#[test]
fn a_damaged_entry_is_built_again() {
    let run = Run::new();
    let files = [("A.java", "class A {}")];
    let cold = run.build(&files, "1", "").0;
    run.cache.0.lock().expect("lock").values_mut().for_each(|value| value.push('0'));
    let (again, parsed, stored) = run.build(&files, "1", "");
    assert_eq!((parsed, stored), (1, 1));
    assert_eq!(again.graphs, cold.graphs);
}

#[test]
fn a_summary_comes_from_the_flow_entry_or_from_an_entry_of_its_own() {
    let run = Run::new();
    let (frontends, dependencies) = run.support("");
    let entries = Entries::new(&frontends, &dependencies, Some(Store { cache: &run.cache, release: "1" }));
    let a = unit("A.java", "class A {}");
    let (first, parsed) = entries.summary(&a).expect("supported");
    assert!(parsed && first.is_some());
    assert_eq!(entries.summary(&a), Some((first.clone(), false)), "the summary-only entry is read");
    assert_eq!(entries.load(&a, false).map(|loaded| loaded.parsed), Some(true), "it holds no graphs for the preparation");
    let b = unit("B.java", "class B {}");
    assert_eq!(entries.load(&b, false).map(|loaded| loaded.stored), Some(true));
    let written = run.cache.len();
    assert_eq!(entries.summary(&b).map(|found| found.1), Some(false), "the flow entry is read");
    assert_eq!(run.cache.len(), written, "and no other entry is written");
    let broken = unit("C.java", "broken");
    assert_eq!(entries.summary(&broken), Some((None, true)));
    assert_eq!(run.cache.len(), written + 1, "only the mark that it does not parse");
    assert_eq!(entries.summary(&broken), Some((None, false)), "and it is not parsed for this again");
    assert_eq!(run.cache.len(), written + 1);
}
