//! Direct cases of the single-statement finders, beyond what the fixtures cover.

use ward_lang_jvm::domain::checks::declarations::main_methods;
use ward_lang_jvm::domain::checks::expressions::inner_assignments;
use ward_lang_jvm::domain::checks::layout::enum_semicolons;
use ward_lang_jvm::domain::checks::modifiers::pattern_finals;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;

use ward_lang_jvm::domain::checks::finder_checks::FindBoxed;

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
    let find = enum_semicolons::enum_semicolon_only();
    assert!(lines(&find, "enum E {\n;\n}\n").is_empty());
    assert_eq!(lines(&find, "enum E {\nA,\nB;\n}\n"), [3]);
}

#[test]
fn a_qualified_type_after_instanceof_binds_no_variable() {
    let find = pattern_finals::unfinal_pattern_variable();
    let source = "class A { boolean f(Object o) { return o instanceof java.util.Map.Entry; } }\n";
    assert!(lines(&find, source).is_empty());
    let bound = "class A { boolean f(Object o) { return o instanceof java.util.Map.Entry e; } }\n";
    assert_eq!(lines(&find, bound), [1]);
}

#[test]
fn a_main_method_needs_one_string_array_parameter() {
    let find = main_methods::main_method();
    assert!(lines(&find, "class A { public static void main(int[] a) {} }\n").is_empty());
    assert_eq!(
        lines(&find, "class A {\n public static void main(String args[]) {}\n}\n"),
        [2]
    );
}

#[test]
fn an_assignment_in_a_while_condition_is_the_reading_idiom() {
    let find = inner_assignments::inner_assignment();
    let source = "class A { void f(java.io.Reader r) throws Exception {\n int c;\n while ((c = r.read()) != -1) { c++; }\n do { c++; } while ((c = r.read()) > 0);\n } }\n";
    assert!(lines(&find, source).is_empty());
}
