//! Direct cases of the switch, declaration, expression and comment finders, beyond what the
//! fixtures cover.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::finder_checks::FindBoxed;
use ward_lang_jvm::domain::checks::{layout::comment_style, classes::declaration_style, expressions::expression_style, switches::switch_style};

fn lines(find: &FindBoxed, source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit).iter().map(|hit| hit.span.start_line()).collect()
}

#[test]
fn a_switch_that_returns_from_every_group_has_an_arrow_form() {
    let find = switch_style::use_enhanced_switch();
    let source = "class A {\n int f(int c) {\n switch (c) {\n case 1: return 1;\n default: throw new RuntimeException();\n }\n }\n}\n";
    assert_eq!(lines(&find, source), [3]);
}

#[test]
fn a_switch_group_that_falls_through_or_breaks_early_keeps_its_colons() {
    let find = switch_style::use_enhanced_switch();
    assert!(lines(&find, "class A { void f(int c) { switch (c) { case 1: g(); case 2: g(); break; } } }\n").is_empty());
    assert!(lines(&find, "class A { void f(int c) { switch (c) { case 1: if (c > 0) { break; } g(); break; } } }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n void f(int c) { switch (c) { case 1: for (;;) { break; } break; } } }\n"), [2]);
}

#[test]
fn a_comment_after_a_closing_brace_or_call_is_not_trailing() {
    let find = comment_style::trailing_comment();
    assert!(lines(&find, "class A { void f() {\n} // end\n}\n").is_empty());
    assert_eq!(lines(&find, "class A {\n int x; // note\n}\n"), [2]);
}

#[test]
fn a_file_is_empty_or_ends_with_any_line_ending_without_a_hit() {
    let find = comment_style::newline_at_end_of_file();
    assert!(lines(&find, "").is_empty());
    assert!(lines(&find, "class A {}\r").is_empty());
    assert_eq!(lines(&find, "class A {}\n\nclass B {}"), [3]);
}

#[test]
fn a_permits_list_with_a_qualified_name_names_another_file() {
    let find = declaration_style::unnecessary_permits_clause();
    assert!(lines(&find, "sealed interface S permits p.A {}\nfinal class A implements S {}\n").is_empty());
    assert_eq!(lines(&find, "sealed interface S permits A {}\nfinal class A implements S {}\n"), [1]);
}

#[test]
fn each_or_that_has_an_unparenthesized_and_operand_is_reported() {
    let find = expression_style::operator_precedence();
    let source = "class A {\n boolean f(boolean a, boolean b, boolean c, boolean d) {\n return a || b && c || d && a;\n }\n}\n";
    assert_eq!(lines(&find, source), [3, 3]);
}

#[test]
fn a_nested_constant_comparison_is_reported_as_one_hit() {
    let find = expression_style::complex_boolean_constant();
    assert_eq!(lines(&find, "class A {\n boolean f() {\n return (1 == 1) && (2 > 1);\n }\n}\n"), [3]);
}
