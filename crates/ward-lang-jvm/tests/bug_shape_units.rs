//! Direct cases of the bug-pattern finders, beyond what the fixtures cover.

use ward_lang_jvm::domain::checks::declarations::array_dimensions;
use ward_lang_jvm::domain::checks::expressions::comparison_shapes;
use ward_lang_jvm::domain::checks::fields::redundant_this;
use ward_lang_jvm::domain::checks::names::type_names;
use ward_lang_jvm::domain::checks::numbers::literal_casts;
use ward_lang_jvm::domain::checks::strings::hard_coded_paths;
use ward_lang_jvm::domain::checks::switches::redundant_breaks;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::finder_checks::FindBoxed;
use ward_lang_jvm::domain::checks::annotations::annotation_bugs;

fn lines(find: &FindBoxed, source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit).iter().map(|hit| hit.span.start_line()).collect()
}

#[test]
fn a_comparison_of_two_constants_is_not_a_yoda_condition() {
    let find = comparison_shapes::yoda_condition();
    assert!(lines(&find, "class A { boolean f() { return 1 == 1; } }\n").is_empty());
    assert!(lines(&find, "class A { boolean f(int x) { return x == 1; } }\n").is_empty());
    assert_eq!(lines(&find, "class A { boolean f(int x) {\n return -1 != x; } }\n"), [2]);
}

#[test]
fn a_comparison_of_two_booleans_is_not_a_literal_comparison() {
    let find = comparison_shapes::boolean_literal_comparison();
    assert!(lines(&find, "class A { boolean f(boolean a, boolean b) { return a == b; } }\n").is_empty());
    assert_eq!(lines(&find, "class A { boolean f(boolean a) {\n return a == false; } }\n"), [2]);
}

#[test]
fn a_long_literal_cast_to_long_is_left_alone() {
    let find = literal_casts::int_literal_cast();
    assert!(lines(&find, "class A { long f() { return (long) 2L; } }\n").is_empty());
    assert!(lines(&find, "class A { long f(int x) { return (long) x; } }\n").is_empty());
    assert_eq!(lines(&find, "class A { long f() {\n return (long) 2; } }\n"), [2]);
}

#[test]
fn a_member_hidden_by_a_lambda_parameter_keeps_its_qualifier() {
    let find = redundant_this::redundant_this(redundant_this::RedundantThisOptions { check_methods: false, allow_adjacent_to_required_this: true });
    let hidden = "class A { int n; void f() {\n java.util.function.IntUnaryOperator g = n -> this.n + n;\n } }\n";
    assert!(lines(&find, hidden).is_empty());
    let plain = "class A { int n; int f() {\n return this.n; } }\n";
    assert_eq!(lines(&find, plain), [2]);
}

#[test]
fn an_inherited_member_keeps_its_qualifier() {
    let find = redundant_this::redundant_this(redundant_this::RedundantThisOptions { check_methods: false, allow_adjacent_to_required_this: true });
    assert!(lines(&find, "class A extends B { int f() { return this.inherited; } }\n").is_empty());
}

#[test]
fn a_static_generic_method_does_not_shadow_the_class_parameter() {
    let find = type_names::type_parameter_shadowing();
    assert!(lines(&find, "class A<T> { static <T> T of(T t) { return t; } }\n").is_empty());
    assert_eq!(lines(&find, "class A<T> {\n <T> T of(T t) { return t; } }\n"), [2]);
}

#[test]
fn a_file_without_a_type_has_no_default_package_type() {
    let find = array_dimensions::default_package();
    assert!(lines(&find, "package a;\nclass A {}\n").is_empty());
    assert!(lines(&find, "// nothing\n").is_empty());
    assert_eq!(lines(&find, "class A {}\n"), [1]);
}

#[test]
fn a_switch_rule_that_does_not_end_with_a_break_is_left_alone() {
    let find = redundant_breaks::unnecessary_break_in_switch();
    let source = "class A { void f(int x) { switch (x) { case 1 -> { g(); } default -> { break; g(); } } } void g() {} }\n";
    assert!(lines(&find, source).is_empty());
}

#[test]
fn a_nullable_boxed_type_and_an_array_are_not_primitives() {
    let find = annotation_bugs::nullable_primitive();
    assert!(lines(&find, "class A { @Nullable Integer a; @Nullable int[] b; }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n @javax.annotation.Nullable int a; }\n"), [2]);
}

#[test]
fn the_same_nullness_annotation_twice_is_not_a_contradiction() {
    let find = annotation_bugs::multiple_nullness_annotations();
    assert!(lines(&find, "class A { @Nullable @Nullable String a; }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n @NonNull @Nullable String a; }\n"), [2]);
}

#[test]
fn a_test_method_named_test_alone_or_followed_by_a_lowercase_letter_is_fine() {
    let find = annotation_bugs::test_method_prefix();
    assert!(lines(&find, "class A { @Test void test() {} @Test void testing() {} }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n @Test void test_two() {} }\n"), [2]);
}

#[test]
fn only_a_capital_and_one_digit_look_like_a_type_parameter() {
    let find = type_names::class_named_like_type_parameter();
    assert!(lines(&find, "class A12 {} class Tree {}\n").is_empty());
    assert_eq!(lines(&find, "class A {}\nclass B2 {}\n"), [1, 2]);
}

#[test]
fn type_parameters_follow_the_naming_forms() {
    let find = type_names::type_parameter_naming();
    assert!(lines(&find, "class A<T, T2, RequestT, E> {}\n").is_empty());
    assert_eq!(lines(&find, "class A<Key,\n V> {}\n"), [1]);
}

#[test]
fn only_the_listed_roots_are_sd_card_paths() {
    let find = hard_coded_paths::hard_coded_sd_card_path();
    assert!(lines(&find, "class A { String a = \"/sdcards\"; String b = \"x/sdcard\"; }\n").is_empty());
    assert_eq!(lines(&find, "class A {\n String a = \"/mnt/media_rw/disk\"; }\n"), [2]);
}
