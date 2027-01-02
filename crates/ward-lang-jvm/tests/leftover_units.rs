//! Direct cases of the text block, usage distance, string builder and partial construction checks.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_frontend::infrastructure::java::JavaFrontend;
use std::collections::BTreeSet;
use ward_lang_jvm::domain::checks::annotations::annotated_member::{Criteria, annotated_member};
use ward_lang_jvm::domain::checks::shapes::compact_accessor::compact_constructor_accessor;
use ward_lang_jvm::domain::checks::equality::equals_checks::unchecked_equals_cast;
use ward_lang_jvm::domain::checks::expressions::expression_checks::pattern_variable_assignment;
use ward_lang_jvm::domain::checks::control_flow::loop_allocation::loop_allocation;
use ward_lang_jvm::domain::checks::concurrency::partial_construction::partial_construction;
use ward_lang_jvm::domain::checks::strings::string_buffer_capacity::insufficient_string_buffer;
use ward_lang_jvm::domain::checks::finder_checks::FindBoxed;
use ward_lang_jvm::domain::checks::layout::text_block::text_block_format;
use ward_lang_jvm::domain::checks::metrics::usage_distance::variable_declaration_usage_distance;

fn run(find: FindBoxed, source: &str) -> Vec<(usize, usize, String)> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    find(&tree, &unit)
        .into_iter()
        .map(|hit| (hit.span.start_line(), hit.span.start_column(), hit.value))
        .collect()
}

fn allocations(source: &str) -> usize {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    loop_allocation()(&tree, &UnitTypeFacts::default()).len()
}

#[test]
fn a_text_block_opening_after_code_and_closing_after_text_is_reported() {
    let good = "class A {\n  String s =\n      \"\"\"\n      hi\n      \"\"\";\n}";
    assert!(run(text_block_format(), good).is_empty());
    let bad = "class A {\n  String s = \"\"\"\n      hi\"\"\";\n}";
    let found = run(text_block_format(), bad);
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].0, 3);
}

#[test]
fn a_variable_used_far_from_its_declaration_is_reported_with_the_distance() {
    let far = "class A { void m() { int x = 1; a(); b(); c(); d(); e(x); } }";
    let found = run(variable_declaration_usage_distance(3, true), far);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].2, "x");
    let near = "class A { void m() { int x = 1; a(); e(x); } }";
    assert!(run(variable_declaration_usage_distance(3, true), near).is_empty());
    let finals = "class A { void m() { final int x = 1; a(); b(); c(); d(); e(x); } }";
    assert!(run(variable_declaration_usage_distance(3, true), finals).is_empty());
    assert_eq!(run(variable_declaration_usage_distance(3, false), finals).len(), 1);
}

#[test]
fn a_builder_with_more_literal_text_than_its_default_capacity_is_reported() {
    let long = "class A { void m() { StringBuilder b = new StringBuilder(); b.append(\"0123456789\"); b.append(\"0123456789\"); } }";
    assert_eq!(run(insufficient_string_buffer(), long).len(), 1);
    let short = "class A { void m() { StringBuilder b = new StringBuilder(); b.append(\"abc\"); } }";
    assert!(run(insufficient_string_buffer(), short).is_empty());
    let sized = "class A { void m() { StringBuilder b = new StringBuilder(64); b.append(\"0123456789\"); b.append(\"0123456789\"); } }";
    assert!(run(insufficient_string_buffer(), sized).is_empty());
}

#[test]
fn a_volatile_field_assigned_then_stored_through_inside_the_lock_is_reported() {
    let bad = "class A { private volatile Box f; Box get() { if (f == null) { synchronized (this) { if (f == null) { f = new Box(); f.x = 1; } } } return f; } }";
    assert_eq!(run(partial_construction(), bad)[0].2, "f");
    let plain = "class A { private volatile int f; void m() { if (f == null) { synchronized (this) { if (f == null) { f = 1; f.x = 1; } } } } }";
    assert!(run(partial_construction(), plain).is_empty());
}

#[test]
fn allocations_in_a_loop_are_reported_unless_exited_or_stored() {
    assert_eq!(allocations("class A { void m() { while (c()) { use(new B()); } } }"), 1);
    assert_eq!(allocations("class A { B m() { while (c()) { return new B(); } } }"), 0);
    assert_eq!(allocations("class A { void m() { while (c()) { arr[0] = new B(); } } }"), 0);
    assert_eq!(allocations("class A { void m() { while (c()) { use(new B()); break; } } }"), 0);
    assert_eq!(allocations("class A { void m() { for (B b = new B(); c(); ) { } } }"), 0);
    assert_eq!(allocations("class A { void m() { use(new B()); } }"), 0);
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn an_annotated_member_with_a_forbidden_modifier_or_missing_annotation_is_reported() {
    let criteria = || Criteria {
        declaration: "fieldDeclaration".to_owned(),
        annotations: set(&["Inject"]),
        modifiers: set(&["final"]),
        absent_modifiers: BTreeSet::new(),
        absent_annotations: set(&["Nullable"]),
        text: None,
    };
    let bad = "class A { @Inject final B b; }";
    assert_eq!(run(annotated_member(criteria()), bad).len(), 1);
    assert!(run(annotated_member(criteria()), "class A { @Inject B b; }").is_empty());
    assert!(run(annotated_member(criteria()), "class A { final B b; }").is_empty());
    assert!(run(annotated_member(criteria()), "class A { @Inject @Nullable final B b; }").is_empty());
}

#[test]
fn a_component_accessor_called_in_a_compact_constructor_is_reported() {
    let bad = "record R(int a, int b) { R { if (a() > 1) { b = 2; } } }";
    assert_eq!(run(compact_constructor_accessor(), bad).len(), 1);
    let this = "record R(int a) { R { use(this.a()); } }";
    assert_eq!(run(compact_constructor_accessor(), this).len(), 1);
    let fine = "record R(int a) { R { use(a); } int twice() { return a() * 2; } }";
    assert!(run(compact_constructor_accessor(), fine).is_empty());
}

#[test]
fn an_equals_that_casts_before_any_class_test_is_reported() {
    let bad = "class A { public boolean equals(Object o) { A a = (A) o; return true; } }";
    assert_eq!(run(unchecked_equals_cast(), bad).len(), 1);
    let guarded = "class A { public boolean equals(Object o) { if (!(o instanceof A)) return false; A a = (A) o; return true; } }";
    assert!(run(unchecked_equals_cast(), guarded).is_empty());
    let by_class = "class A { public boolean equals(Object o) { if (o.getClass() != A.class) return false; A a = (A) o; return true; } }";
    assert!(run(unchecked_equals_cast(), by_class).is_empty());
    let other = "class A { public boolean equals(A o) { A a = (A) o; return true; } }";
    assert!(run(unchecked_equals_cast(), other).is_empty());
}

#[test]
fn assigning_a_pattern_variable_is_reported_in_its_own_method_only() {
    let bad = "class A { void m(Object o) { if (o instanceof String s) { s = \"x\"; } } }";
    assert_eq!(run(pattern_variable_assignment(), bad)[0].2, "s");
    let other = "class A { void m(Object o) { if (o instanceof String s) { } } void n() { String s; s = \"x\"; } }";
    assert!(run(pattern_variable_assignment(), other).is_empty());
    let qualified = "class A { void m(Object o) { boolean b = o instanceof java.lang.String; } }";
    assert!(run(pattern_variable_assignment(), qualified).is_empty());
}
