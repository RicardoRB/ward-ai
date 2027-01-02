//! A protected method of a final class that may override one of a superclass from another file is
//! not proven to need a weaker access, so it is reported with low certainty, and not at all when
//! `@Override` says that it does override.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::modifiers::protected_in_final::PROTECTED_IN_FINAL;

/// The line of each finding and whether it has low certainty.
fn found(text: &str) -> Vec<(usize, bool)> {
    let unit = SourceUnit::new("Leaf.java", AnalysisLanguage::Java, text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    PROTECTED_IN_FINAL(&tree, &unit).into_iter().map(|hit| (hit.span.start_line(), hit.low)).collect()
}

#[test]
fn a_method_under_a_superclass_of_another_file_is_low() {
    let text = "final class Leaf extends Elsewhere {\n  protected void run() {}\n  protected int total;\n}\n";
    assert_eq!(found(text), [(2, true), (3, false)]);
}

#[test]
fn a_method_of_a_final_class_without_a_superclass_is_high() {
    let text = "final class Leaf extends Object {\n  protected void run() {}\n}\n";
    assert_eq!(found(text), [(2, false)]);
}

#[test]
fn an_override_annotation_under_a_superclass_of_another_file_is_not_reported() {
    let text = "final class Leaf extends Elsewhere {\n  @Override\n  protected void run() {}\n}\n";
    assert_eq!(found(text), []);
}
