//! `simplify-boolean-expression` reports a comparison with a boolean literal with low certainty
//! and leaves one alone when a `?.` step makes its operand a nullable `Boolean`: the fixtures check
//! only high findings, so the low ones are checked here, as are those of
//! `explicit-collection-element-access-method`.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::kotlin::syntax_rows::{explicit_element_access, simplify_boolean_expression, Find, Options};

fn lines_of(source: &str) -> Vec<usize> {
    found_lines(simplify_boolean_expression, source)
}

fn found_lines(find: Find, source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("A.kt", AnalysisLanguage::Kotlin, source).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    let options = Options { message: "m".to_owned(), max: 0, pattern: None, names: BTreeSet::new() };
    let mut lines: Vec<usize> = find(&tree, &options)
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

#[test]
fn a_get_call_is_reported_only_on_a_receiver_known_to_have_an_index_operator() {
    let source = "class Grid { operator fun get(at: Int): Int = at }\nclass Client { fun get(url: String) = url }\nfun f(grid: Grid, table: Map<Int, Int>, client: Client, field: Field) {\n    grid.get(0)\n    table.get(1)\n    ArrayList<Int>().get(0)\n    client.get(\"u\")\n    field.get(this)\n    Client().get(\"u\")\n}\n";
    assert_eq!(found_lines(explicit_element_access, source), vec![4, 5, 6]);
}
