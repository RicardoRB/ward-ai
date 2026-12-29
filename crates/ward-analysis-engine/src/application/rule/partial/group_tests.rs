//! Checks after edits in a project of two languages (#1406).
use super::tests::{Matcher, Parser, messages, messages_of, rule, run_over};
use super::*;
use crate::application::rule::related::tests::{DeclaresItsFile, Edges, Kept, Words};
use crate::application::rule::{CachedRun, FrontendSupport};
use crate::domain::rule::{RuleCapability, RuleDefinition};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::{Java, Python};
use ward_analysis_api::domain::ir::AnalysisSeverity;
use ward_analysis_api::domain::port::{DependencySupport, LanguageFrontend};

/// A project of Java and Python files and one cache, where `A.java` depends on `B.java` and
/// `a.py` on `b.py`, each language with a resolver of its own.
struct Project {
    cache: Kept,
    engine: RuleEngine,
}

impl Project {
    fn new() -> Self {
        let support = |language, from, to| DependencySupport { language, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(vec![(from, to)])) };
        let engine = RuleEngine::new(Arc::new(Matcher)).with_dependencies(vec![support(Java, "A.java", "B.java"), support(Python, "a.py", "b.py")]);
        Self { cache: Kept::default(), engine }
    }

    /// A partial run of the `edited` paths, or a full run when there are none.
    fn run(&self, files: &[(&str, &str)], rules: &[RuleDefinition], edited: &[&str]) -> CachedRun {
        let language = |path: &str| if path.ends_with(".py") { Python } else { Java };
        let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, language(path), *text).expect("unit")).collect();
        let frontend = |language| FrontendSupport::new(language, Arc::new(Parser) as Arc<dyn LanguageFrontend>).with_flow(Arc::new(Words)).with_capabilities([RuleCapability::Taint]);
        run_over((&self.engine, &self.cache), (&units, &[frontend(Java), frontend(Python)]), rules, edited)
    }
}

const BEFORE: [(&str, &str); 4] = [("A.java", "main run"), ("B.java", "run load"), ("a.py", "main go"), ("b.py", "go send")];
const AFTER: [(&str, &str); 4] = [("A.java", "main run extra"), ("B.java", "run load"), ("a.py", "main go"), ("b.py", "go send")];

/// Rules of two groups, or with `both` one rule that reads the files of both languages.
fn rules(both: bool) -> Vec<RuleDefinition> {
    let calls = rule("ward:java/calls", Java, RuleCapability::Taint, "reads");
    let other = rule("ward:python/calls", Python, RuleCapability::Taint, "reads");
    if !both {
        return vec![calls, other];
    }
    vec![RuleDefinition::new("ward:architecture/both", [Java, Python], RuleCapability::Taint, AnalysisSeverity::Error, "reads").expect("rule")]
}

#[test]
fn an_edited_run_makes_the_keys_of_a_full_run_whether_the_languages_are_read_apart_or_together() {
    for both in [false, true] {
        let project = Project::new();
        drop(project.run(&BEFORE, &rules(both), &[]));
        let partial = project.run(&AFTER, &rules(both), &["A.java"]);
        assert_eq!((partial.analyzed, partial.cached), (1, 0), "{both}");
        assert_eq!(messages(&partial), messages_of(&Project::new().run(&AFTER, &rules(both), &[]), "A.java"), "{both}");
        assert!(messages(&partial).iter().any(|message| message.ends_with("reads load")), "{:?}", messages(&partial));
        let full = project.run(&AFTER, &rules(both), &[]);
        assert_eq!((full.analyzed, full.cached), (0, 4), "{both}: the key of the edited file is that of a full run");
    }
}

#[test]
fn a_file_of_a_language_that_is_not_read_and_cannot_be_parsed_fails_the_edited_run_as_it_fails_a_full_one() {
    let files = [("A.java", "main run"), ("B.java", "run load"), ("b.py", "panic")];
    let errors = |run: CachedRun| run.result.execution_errors().to_vec();
    let failed = |project: &Project, edited: &[&str]| errors(project.run(&files, &rules(false), edited));
    let project = Project::new();
    let full = failed(&project, &[]);
    assert_eq!(full.iter().filter_map(|error| error.path.as_deref()).collect::<Vec<_>>(), ["b.py"]);
    assert_eq!(failed(&project, &["A.java"]), full, "after a full run");
    assert_eq!(failed(&Project::new(), &["A.java"]), full, "without a cache");
}
