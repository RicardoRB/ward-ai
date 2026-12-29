//! A frontend that panics fails the run, and nothing a run made without the file is kept.
use super::tests::{Matcher, messages, rule, run_over, span};
use crate::application::rule::related::tests::{DeclaresItsFile, Edges, Kept, Words};
use crate::application::rule::{CachedRun, FrontendSupport, StageInputs};
use crate::domain::rule::RuleCapability;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{DependencySupport, LanguageFrontend, ParseResult};
use super::*;

const FILES: [(&str, &str); 3] = [("A.java", "main run"), ("B.java", "run load"), ("C.java", "other stop")];

/// Panics on the parse of `B.java` whose number is `failing`, counted from 1, and on no other.
struct PanicsOnce {
    failing: usize,
    parsed: AtomicUsize,
}

impl LanguageFrontend for PanicsOnce {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        if unit.path() == "B.java" {
            let number = self.parsed.fetch_add(1, Ordering::Relaxed) + 1;
            assert_ne!(number, self.failing, "the frontend fails");
        }
        ParseResult { tree: SyntaxNode::leaf("x", span()), diagnostics: Vec::new() }
    }
}

struct Project {
    cache: Kept,
    engine: RuleEngine,
    frontends: [FrontendSupport; 1],
    units: Vec<SourceUnit>,
}

impl Project {
    /// `A.java` depends on `B.java`; with `follows`, the files a taint rule reads are prepared first.
    fn new(failing: usize, follows: bool) -> Self {
        let dependencies = DependencySupport { language: AnalysisLanguage::Java, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(vec![("A.java", "B.java")])) };
        let engine = RuleEngine::new(Arc::new(Matcher));
        let engine = if follows { engine.with_dependencies(vec![dependencies]) } else { engine };
        let parser = Arc::new(PanicsOnce { failing, parsed: AtomicUsize::default() }) as Arc<dyn LanguageFrontend>;
        let support = FrontendSupport::new(AnalysisLanguage::Java, parser).with_flow(Arc::new(Words)).with_capabilities([RuleCapability::Taint]);
        let units = FILES.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit")).collect();
        Self { cache: Kept::default(), engine, frontends: [support], units }
    }

    fn run(&self, edited: &[&str]) -> CachedRun {
        let java = AnalysisLanguage::Java;
        let capability = if self.engine.dependencies().is_empty() { RuleCapability::Syntax } else { RuleCapability::Taint };
        let rules = [rule("ward:java/calls", java, capability, "reads")];
        run_over((&self.engine, &self.cache), (&self.units, &self.frontends), &rules, edited)
    }
}

fn failed(run: &CachedRun) -> Vec<&str> {
    run.result.execution_errors().iter().filter_map(|error| error.path.as_deref()).collect()
}

/// The first run of `edited` fails for `B.java`, and the second gives what a run without a cache gives.
fn fails_once_and_then_gives_the_whole_result((failing, follows): (usize, bool), edited: &[&str]) {
    let project = Project::new(failing, follows);
    assert_eq!(failed(&project.run(edited)), ["B.java"], "failing={failing} follows={follows} edited={edited:?}");
    let again = project.run(edited);
    let fresh = Project::new(0, follows).run(edited);
    assert_eq!(failed(&again), Vec::<&str>::new(), "failing={failing} follows={follows} edited={edited:?}");
    assert_eq!(messages(&again), messages(&fresh), "failing={failing} follows={follows} edited={edited:?}");
}

#[test]
fn a_panic_of_the_preparation_fails_the_full_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result((1, true), &[]);
}

#[test]
fn a_panic_of_the_parse_of_a_unit_fails_the_full_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result((1, false), &[]);
}

#[test]
fn a_panic_after_an_edit_of_a_file_that_reads_it_fails_the_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result((1, true), &["A.java"]);
}

#[test]
fn a_panic_after_an_edit_of_the_file_itself_fails_the_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result((1, true), &["B.java"]);
    fails_once_and_then_gives_the_whole_result((1, false), &["B.java"]);
}

#[test]
fn a_stage_whose_frontend_panics_is_not_kept() {
    let project = Project::new(1, false);
    let rules = [rule("ward:java/duplicate-code", AnalysisLanguage::Java, RuleCapability::Syntax, "")];
    let inputs = StageInputs { cache: &project.cache, version: "1", release: "1", extra: "", units: &project.units, frontends: &project.frontends };
    drop(project.engine.run_duplicates_cached(&inputs, &rules));
    let kept = project.cache.0.lock().expect("lock").len();
    drop(project.engine.run_duplicates_cached(&inputs, &rules));
    assert_eq!(project.cache.0.lock().expect("lock").len(), kept + 2, "the entry of the file and that of the stage");
}
