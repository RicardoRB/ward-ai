//! `simplify-boolean-expression` reports a comparison with a boolean literal with low certainty
//! and leaves one alone when a `?.` step makes its operand a nullable `Boolean`: the fixtures check
//! only high findings, so the low ones are checked here.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::kotlin::syntax_rows::{simplify_boolean_expression, Options};

fn lines_of(source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("A.kt", AnalysisLanguage::Kotlin, source).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    let options = Options { message: "m".to_owned(), max: 0, pattern: None, names: BTreeSet::new() };
    let mut lines: Vec<usize> = simplify_boolean_expression(&tree, &options)
        .iter()
        .filter_map(|m| m.span.as_ref().map(|span| span.start_line()))
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn a_comparison_of_a_plain_boolean_with_a_literal_is_reported() {
    let source = "fun f(o: Other) {\n    if (o.ready == true) run()\n    if (false != o.ready) run()\n}\n";
    assert_eq!(lines_of(source), vec![2, 3]);
}

#[test]
fn a_comparison_of_a_safe_call_with_a_literal_is_left_alone() {
    let source = "fun f(o: Other?, t: String?) {\n    if (o?.ready == true) run()\n    if (o?.next?.ready != false) run()\n    if (t?.let { it.isEmpty() || it.length > 3 } != false) run()\n    if (false != o?.ready) run()\n    if ((o as? Other)?.ready == true) run()\n}\n";
    assert_eq!(lines_of(source), Vec::<usize>::new());
}
