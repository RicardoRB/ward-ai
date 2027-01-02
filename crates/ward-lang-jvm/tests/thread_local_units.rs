//! The findings are low, which the fixture run of a rule that reads types leaves out, so both
//! fixtures of the rule are read here.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::classes::declaration_style::thread_local_usage;

fn lines(source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("Sample.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    thread_local_usage()(&tree, &unit).iter().map(|hit| hit.span.start_line()).collect()
}

#[test]
fn every_thread_local_of_the_violating_fixture_is_reported() {
    let source = include_str!("../../../testdata/rules/java/thread-local-usage/violating.java");
    let declared: Vec<usize> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("final ThreadLocal<") || line.contains("    ThreadLocal<"))
        .map(|(at, _)| at + 1)
        .collect();
    assert_eq!(declared, lines(source));
}

#[test]
fn no_thread_local_of_the_passing_fixture_is_reported() {
    let source = include_str!("../../../testdata/rules/java/thread-local-usage/passing.java");
    assert_eq!(Vec::<usize>::new(), lines(source));
}
