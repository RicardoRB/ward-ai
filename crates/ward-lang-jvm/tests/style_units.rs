//! Direct cases of the single-statement finders, beyond what the fixtures cover.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::style_checks;
use ward_lang_jvm::domain::checks::support::FindBoxed;

fn lines(find: &FindBoxed, source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit)
        .iter()
        .map(|hit| hit.span.start_line())
        .collect()
}

#[test]
fn an_enum_without_constants_keeps_its_semicolon() {
    let find = style_checks::enum_semicolon_only();
    assert!(lines(&find, "enum E {\n;\n}\n").is_empty());
    assert_eq!(lines(&find, "enum E {\nA,\nB;\n}\n"), [3]);
}

#[test]
fn a_qualified_type_after_instanceof_binds_no_variable() {
    let find = style_checks::unfinal_pattern_variable();
    let source = "class A { boolean f(Object o) { return o instanceof java.util.Map.Entry; } }\n";
    assert!(lines(&find, source).is_empty());
    let bound = "class A { boolean f(Object o) { return o instanceof java.util.Map.Entry e; } }\n";
    assert_eq!(lines(&find, bound), [1]);
}

#[test]
fn a_getter_of_another_variable_is_not_the_caught_message() {
    let find = style_checks::cause_message_in_constructor();
    let source = "class A { void f(Exception other) {\n try { g(); } catch (Exception e) {\n throw new X(other.getMessage());\n }\n } }\n";
    assert!(lines(&find, source).is_empty());
}

#[test]
fn a_main_method_needs_one_string_array_parameter() {
    let find = style_checks::main_method();
    assert!(lines(&find, "class A { public static void main(int[] a) {} }\n").is_empty());
    assert_eq!(
        lines(&find, "class A {\n public static void main(String args[]) {}\n}\n"),
        [2]
    );
}

#[test]
fn an_assignment_in_a_while_condition_is_the_reading_idiom() {
    let find = style_checks::inner_assignment();
    let source = "class A { void f(java.io.Reader r) throws Exception {\n int c;\n while ((c = r.read()) != -1) { c++; }\n do { c++; } while ((c = r.read()) > 0);\n } }\n";
    assert!(lines(&find, source).is_empty());
}
