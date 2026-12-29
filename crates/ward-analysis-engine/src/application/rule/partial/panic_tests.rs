//! A frontend that panics fails the run, and nothing a run made without the file is kept.
use super::tests::{Matcher, messages, rule, run_over, span};
use crate::application::rule::related::tests::{DeclaresItsFile, Edges, Kept, Words};
use crate::application::rule::{CachedRun, FrontendSupport, StageInputs};
use crate::domain::rule::RuleCapability;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{DependencySupport, LanguageFrontend, ParseResult};
use super::*;

const NEVER: RangeInclusive<usize> = 0..=0;
const FILES: [(&str, &str); 3] = [("A.java", "main run"), ("B.java", "run load"), ("C.java", "other stop")];

/// Panics on the parses of `B.java` whose numbers, counted from 1, are in `failing`.
struct PanicsOnce {
    failing: RangeInclusive<usize>,
    parsed: AtomicUsize,
}

impl LanguageFrontend for PanicsOnce {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        if unit.path() == "B.java" {
            let number = self.parsed.fetch_add(1, Ordering::Relaxed) + 1;
            assert!(!self.failing.contains(&number), "the frontend fails");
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
    fn new(failing: RangeInclusive<usize>, follows: bool) -> Self {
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
fn fails_once_and_then_gives_the_whole_result(follows: bool, edited: &[&str]) {
    let project = Project::new(1..=1, follows);
    assert_eq!(failed(&project.run(edited)), ["B.java"], "follows={follows} edited={edited:?}");
    let again = project.run(edited);
    let fresh = Project::new(NEVER, follows).run(edited);
    assert_eq!(failed(&again), Vec::<&str>::new(), "follows={follows} edited={edited:?}");
    assert_eq!(messages(&again), messages(&fresh), "follows={follows} edited={edited:?}");
}

#[test]
fn a_panic_of_the_preparation_fails_the_full_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result(true, &[]);
}

#[test]
fn a_panic_of_the_parse_of_a_unit_fails_the_full_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result(false, &[]);
}

#[test]
fn a_panic_after_an_edit_of_a_file_that_reads_it_fails_the_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result(true, &["A.java"]);
}

#[test]
fn a_panic_after_an_edit_of_the_file_itself_fails_the_run_and_is_not_kept() {
    fails_once_and_then_gives_the_whole_result(true, &["B.java"]);
    fails_once_and_then_gives_the_whole_result(false, &["B.java"]);
}

/// The errors and the number of cache entries of the duplicate-code stage.
fn stage(project: &Project) -> (Vec<String>, usize) {
    let rules = [rule("ward:java/duplicate-code", AnalysisLanguage::Java, RuleCapability::Syntax, "")];
    let inputs = StageInputs { cache: &project.cache, version: "1", release: "1", extra: "", units: &project.units, frontends: &project.frontends };
    let (_, errors) = project.engine.run_duplicates_cached(&inputs, &rules);
    (errors.into_iter().filter_map(|error| error.path).collect(), project.cache.0.lock().expect("lock").len())
}

#[test]
fn a_panic_that_only_a_stage_sees_fails_the_run_and_the_stage_is_not_kept() {
    // the units parse the file first and are cached; only the parse of the stage fails
    let project = Project::new(2..=2, false);
    assert_eq!(failed(&project.run(&[])), Vec::<&str>::new());
    let units = project.cache.0.lock().expect("lock").len();
    assert_eq!(project.run(&[]).cached, 3);
    let (errors, after) = stage(&project);
    assert_eq!((errors, after), (vec!["B.java".to_owned()], units + 2), "the tokens of the two other files alone");
    assert_eq!(stage(&project), (Vec::new(), units + 4), "the tokens of the file and the entry of the stage");
}

#[test]
fn a_stage_is_not_kept_when_the_file_had_failed_before_it() {
    let project = Project::new(1..=2, false);
    assert_eq!(failed(&project.run(&[])), ["B.java"]);
    let units = project.cache.0.lock().expect("lock").len();
    assert_eq!(stage(&project), (vec!["B.java".to_owned()], units + 2));
}
