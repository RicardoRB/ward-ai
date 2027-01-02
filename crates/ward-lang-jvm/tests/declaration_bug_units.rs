//! Direct cases of the declaration, literal and operand finders, beyond what the fixtures cover.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::finder_checks::FindBoxed;
use ward_lang_jvm::domain::checks::{declarations::declaration_bugs, numbers::literal_bugs};

fn lines(find: &FindBoxed, source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit).iter().map(|hit| hit.span.start_line()).collect()
}

#[test]
fn a_class_body_with_an_anonymous_body_is_not_a_boxed_constructor() {
    let find = literal_bugs::boxed_primitive_constructor();
    assert!(lines(&find, "class A { Object o = new Integer(1) {}; }\n").is_empty());
    assert!(lines(&find, "class A { Object o = new Integer(); }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n Object o = new java.lang.Long(1); }\n"), [2]);
}

#[test]
fn a_decimal_double_is_the_only_float_literal_kind_the_big_decimal_check_reports() {
    let find = literal_bugs::big_decimal_literal_double();
    assert!(lines(&find, "class A { Object o = new BigDecimal(2); Object p = new BigDecimal(s); }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n Object o = new BigDecimal(2.5d); }\n"), [2]);
}

#[test]
fn a_literal_keeps_its_digits_when_the_type_holds_them() {
    let find = literal_bugs::floating_point_literal_precision();
    assert!(lines(&find, "class A { double a = 0.30000000000000004; float b = 3.4028235e38f; double c = 0x1p3; }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n float a = 1.23456789f; }\n"), [2]);
}

#[test]
fn only_a_zero_literal_is_a_negative_zero_attempt() {
    let find = literal_bugs::attempted_negative_zero();
    assert!(lines(&find, "class A { int a = -1; int b = - x; int c = -10; }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n int a = -0; }\n"), [2]);
}

#[test]
fn a_return_with_a_value_or_inside_a_branch_does_not_end_the_method() {
    let find = declaration_bugs::return_at_the_end_of_void_function();
    assert!(lines(&find, "class A { void f(boolean b) { if (b) { return; } g(); } int h() { return 1; } void g() {} }\n").is_empty());
    assert_eq!(lines(&find, "interface A {\n default void f() {\n g();\n return;\n } void g(); }\n"), [4]);
}

#[test]
fn a_continue_with_a_label_or_outside_the_last_place_stays() {
    let find = declaration_bugs::redundant_control_flow();
    let kept = "class A { void f() { outer: for (;;) { for (;;) { continue outer; } } } void g() { while (true) { continue; g(); } } }\n";
    assert!(lines(&find, kept).is_empty());
    assert_eq!(lines(&find, "class A { void f() {\n do {\n g();\n continue;\n } while (x()); } }\n"), [4]);
}

#[test]
fn a_type_that_implements_one_of_the_two_contracts_is_fine() {
    let find = declaration_bugs::iterable_and_iterator();
    assert!(lines(&find, "class A implements Iterable<String> {}\nclass B implements Iterator<String> {}\n").is_empty());
    assert_eq!(lines(&find, "class A implements java.lang.Iterable<String>, java.util.Iterator<String> {}\n"), [1]);
}

#[test]
fn a_loop_variable_changed_only_in_the_header_is_fine() {
    let find = declaration_bugs::increment_in_for_loop_and_header();
    assert!(lines(&find, "class A { void f() { for (int i = 0; i < 3; i++) { g(i); } for (;;) { i++; } } }\n").is_empty());
    assert_eq!(lines(&find, "class A { void f() { for (int i = 0; i < 3; i += 2) {\n i = 7;\n } } }\n"), [2]);
}

#[test]
fn a_type_parameter_used_in_a_bound_or_a_parameter_is_used() {
    let find = declaration_bugs::type_parameter_unused_in_formals();
    assert!(lines(&find, "class A { <T, U extends T> T f(U u) { return null; } <T> T g(T t) { return t; } <T> T[] h(T[] t) { return t; } }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n <T> T[] f() { return null; } }\n"), [2]);
}

#[test]
fn an_unused_type_parameter_of_an_override_is_left_alone() {
    let find = declaration_bugs::unused_type_parameter();
    assert!(lines(&find, "class A { @Override <T> void f() {} }\n").is_empty());
    assert_eq!(lines(&find, "class A<T extends B<U>, U> {\n T t;\n}\nrecord R<V>(int a) {}\n"), [4]);
}

#[test]
fn an_import_of_a_top_level_type_or_a_wildcard_is_not_a_bad_import() {
    let find = declaration_bugs::bad_import();
    assert!(lines(&find, "import com.example.Builder;\nimport com.example.Outer.*;\nimport static com.example.Outer.*;\nimport static a.B.size;\n").is_empty());
    assert_eq!(lines(&find, "package p;\nimport com.example.Outer.Key;\n"), [2]);
}

#[test]
fn an_equals_that_takes_two_parameters_is_not_the_object_equals() {
    let find = declaration_bugs::equals_using_hash_code();
    assert!(lines(&find, "class A { boolean equals(A a, A b) { return a.hashCode() == b.hashCode(); } int h() { return hashCode(); } }\n").is_empty());
}

#[test]
fn a_parameter_that_matches_a_field_exactly_is_not_inconsistent() {
    let find = declaration_bugs::inconsistent_capitalization();
    assert!(lines(&find, "class A { int userId; void f(int userId, int other) {} }\n").is_empty());
    assert_eq!(lines(&find, "class A { int userId;\n void f(int userID) {} }\n"), [2]);
}

#[test]
fn a_constant_case_name_needs_two_characters_and_no_lowercase() {
    let find = declaration_bugs::constant_field();
    assert!(lines(&find, "class A { int X; int Max; int ABc; static final int SIZE = 1; }\ninterface B { int LIMIT = 1; }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n int MAX_1; }\n"), [2]);
}
