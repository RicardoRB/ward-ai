//! Direct cases of `shift-of-sum`: shifts are read from operator tokens, never from text (#1018).

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::numbers::shift_of_sum::shift_of_sum;

fn values(expression: &str) -> Vec<String> {
    let source = format!("class A {{ Object f(int x, int y, char c) {{ return {expression}; }} }}");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    shift_of_sum()(&tree, &unit)
        .into_iter()
        .map(|hit| hit.value)
        .collect()
}

#[test]
fn a_shift_by_an_unparenthesized_sum_is_reported_with_its_text() {
    assert_eq!(values("x << 8 + y"), ["x<<8+y"]);
    assert_eq!(values("x >>> y - 1"), ["x>>>y-1"]);
}

#[test]
fn shift_characters_in_literals_and_parenthesized_sums_are_not_shifts() {
    assert!(values("\"<<\" + x + \">>\"").is_empty());
    assert!(values("'<' + \"<\" + c + \">>\" + (c - 1)").is_empty());
    assert!(values("x << (y - 1)").is_empty());
    assert!(values("x + y << 2").is_empty());
}
