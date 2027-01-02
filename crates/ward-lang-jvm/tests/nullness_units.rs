//! Direct cases of the nullness checks, beyond what the fixtures cover.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmLibrary};
use ward_lang_jvm::domain::checks::nullness::annotation_rules::{finder, names, plain};
use ward_lang_jvm::domain::checks::nullness::nullness_markers::return_missing_nullable;

fn tree(text: &str) -> SyntaxNode {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, text).expect("unit");
    JavaFrontend.parse(&unit).tree
}

/// The values the rule reports for `source`, with no type facts.
fn values(rule: &str, source: &str) -> Vec<String> {
    let find = finder(rule).expect("rule");
    find(&tree(source), &UnitTypeFacts::default())
        .into_iter()
        .map(|hit| hit.value)
        .collect()
}

const MARKED: &str = "@NullMarked class A {\n";

#[test]
fn every_rule_name_has_a_finder() {
    assert_eq!(names().len(), 29);
    assert!(names().iter().all(|name| finder(name).is_some()));
    assert!(finder("no-such-rule").is_none());
}

#[test]
fn a_returned_null_is_reported_in_a_marked_class_only() {
    let body = "String f() { return null; } }";
    assert_eq!(values("return-nullable", &format!("{MARKED}{body}")), ["null"]);
    assert!(values("return-nullable", &format!("class A {{\n{body}")).is_empty());
}

#[test]
fn a_nullable_parameter_that_is_checked_is_not_returned_as_nullable() {
    let source = format!(
        "{MARKED}String f(@Nullable String s) {{ if (s == null) {{ return \"\"; }} return s; }} }}"
    );
    assert!(values("return-nullable", &source).is_empty());
    let unchecked = format!("{MARKED}String f(@Nullable String s) {{ return s; }} }}");
    assert_eq!(values("return-nullable", &unchecked), ["s"]);
}

#[test]
fn a_field_without_initializer_is_reported_unless_a_constructor_exists() {
    let body = "String name;";
    assert_eq!(
        values("field-no-init", &format!("{MARKED}{body} }}")),
        ["name"]
    );
    let with_constructor = format!("{MARKED}{body} A() {{}} }}");
    assert!(values("field-no-init", &with_constructor).is_empty());
    assert_eq!(values("method-no-init", &with_constructor), ["name"]);
}

#[test]
fn a_constructor_that_sets_the_field_is_clean() {
    let source = format!("{MARKED}String name; A(String n) {{ this.name = n; }} }}");
    assert!(values("method-no-init", &source).is_empty());
}

#[test]
fn an_override_that_returns_nullable_breaks_a_non_null_return() {
    let source = format!(
        "{MARKED}}}\n@NullMarked interface B {{ String f(); }}\n@NullMarked class C implements B {{ @Nullable public String f() {{ return null; }} }}"
    );
    assert_eq!(values("wrong-override-return", &source), ["f"]);
}

#[test]
fn a_precondition_added_by_an_override_is_reported_once_per_field() {
    let source = "interface B { void f(); }\nclass C implements B { @RequiresNonNull(\"a\") public void f() {} }";
    assert_eq!(values("wrong-override-precondition", source), ["a"]);
}

#[test]
fn get_on_an_empty_optional_is_reported_for_a_literal_and_a_guarded_variable() {
    let source = "class A { void f(Optional<String> o) { Optional.empty().get(); if (o.isEmpty()) { o.get(); } } }";
    assert_eq!(
        values("get-on-empty-optional", source),
        ["Optional.empty()", "o"]
    );
}

#[test]
fn a_nullable_type_use_on_a_primitive_needs_a_type_use_import() {
    let body = "class A { @Nullable int x; }";
    assert!(values("unrecognized-nullness-annotation-location", body).is_empty());
    let imported = format!("import org.jspecify.annotations.Nullable;\n{body}");
    assert_eq!(
        values("unrecognized-nullness-annotation-location", &imported),
        ["int"]
    );
}

#[test]
fn a_nullable_argument_for_a_type_parameter_that_forbids_it_is_reported() {
    let source = "class Box<T> {}\nclass A { Box<@Nullable String> b; }";
    assert_eq!(values("type-parameter-cannot-be-nullable", source), ["Box"]);
    let allowed = "class Box<@Nullable T> {}\nclass A { Box<@Nullable String> b; }";
    assert!(values("type-parameter-cannot-be-nullable", allowed).is_empty());
}

#[test]
fn a_null_stored_in_a_non_null_array_is_reported() {
    let source = format!("{MARKED}String[] a = new String[1]; void f() {{ a[0] = null; }} }}");
    assert_eq!(values("assign-nullable-to-nonnull-array", &source), ["a"]);
}

#[test]
fn a_member_access_on_a_nullable_parameter_is_reported_until_it_is_checked() {
    let open = "class A { void f(@Nullable String s) { s.length(); } }";
    assert_eq!(values("dereference-nullable", open), ["s"]);
    let checked = "class A { void f(@Nullable String s) { if (s != null) { s.length(); } } }";
    assert!(values("dereference-nullable", checked).is_empty());
}

#[test]
fn a_map_get_that_is_dereferenced_is_reported_unless_the_key_was_asked_for() {
    let open = "class A { void f(Map<String, String> m) { m.get(\"k\").length(); } }";
    assert_eq!(values("dereference-nullable", open), ["m.get(\"k\")"]);
    let asked = "class A { void f(Map<String, String> m) { if (m.containsKey(\"k\")) { m.get(\"k\").length(); } } }";
    assert!(values("dereference-nullable", asked).is_empty());
}

fn plain_hits(find: fn(&SyntaxNode) -> Vec<ward_lang_jvm::domain::checks::finder_checks::Hit>, source: &str) -> Vec<String> {
    find(&tree(source)).into_iter().map(|hit| hit.value).collect()
}

#[test]
fn a_parameter_that_is_only_dereferenced_is_reported_unless_it_is_compared() {
    let only = "class A { void f(@Nullable String s) { s.length(); } }";
    assert_eq!(plain_hits(plain::nullable_parameter_dereferenced, only), ["s"]);
    let compared = "class A { void f(@Nullable String s) { if (s == null) return; s.length(); } }";
    assert!(plain_hits(plain::nullable_parameter_dereferenced, compared).is_empty());
}

#[test]
fn a_call_of_a_method_that_returns_null_followed_by_a_member_access_is_reported() {
    let source = "class A { String f() { return null; } int g() { return f().length(); } }";
    assert_eq!(plain_hits(plain::null_return_dereference, source), ["f"]);
    let guarded = "class A { String f() { return null; } int g() { String v = f(); return v == null ? 0 : v.length(); } }";
    assert!(plain_hits(plain::null_return_dereference, guarded).is_empty());
}

#[test]
fn a_nested_type_after_a_nullable_annotation_needs_the_type_use_import() {
    let body = "class A { @Nullable Outer.Inner x; }";
    assert!(plain_hits(plain::nullable_on_containing_class, body).is_empty());
    let imported = format!("import org.jspecify.annotations.Nullable;\n{body}");
    assert_eq!(plain_hits(plain::nullable_on_containing_class, &imported).len(), 1);
}

#[test]
fn a_class_without_constructor_leaves_its_non_null_field_unset() {
    let source = "class A { @NonNull String s; }";
    assert_eq!(plain_hits(plain::nonnull_field_init, source).len(), 1);
    let set = "class A { @NonNull String s; A(String t) { this.s = t; } }";
    assert!(plain_hits(plain::nonnull_field_init, set).is_empty());
}

#[test]
fn get_on_an_absent_optional_needs_an_optional_receiver_that_is_not_reassigned() {
    let guard = |declared: &str, body: &str| {
        format!("class A {{ String f({declared} x) {{ if (x.isEmpty()) {{ {body} }} return \"\"; }} }}")
    };
    let read = "return x.get();";
    assert_eq!(values("get-on-empty-optional", &guard("Optional<String>", read)), ["x"]);
    assert!(values("get-on-empty-optional", &guard("java.util.List<String>", "return x.get(0);")).is_empty());
    assert!(values("get-on-empty-optional", &guard("Box", read)).is_empty());
    let refilled = "x = other(); return x.get();";
    assert!(values("get-on-empty-optional", &guard("Optional<String>", refilled)).is_empty());
}

#[test]
fn a_field_check_reaches_a_private_helper_only_when_every_call_is_guarded() {
    let source = |caller: &str, helper: &str| {
        format!(
            "{MARKED}@Nullable String s;\n{caller}\n{helper} String h() {{ return s.trim(); }} }}"
        )
    };
    let early = "String a() { if (s == null) { return \"\"; } return h(); }";
    let unguarded = "String b() { return h(); }";
    assert!(values("dereference-nullable", &source(early, "private")).is_empty());
    assert_eq!(values("dereference-nullable", &source(early, "")), ["s"]);
    let both = format!("{early}\n{unguarded}");
    assert_eq!(values("dereference-nullable", &source(&both, "private")), ["s"]);
    let throws = "String c() { if (this.s == null) { throw new IllegalStateException(); } return this.h(); }";
    assert!(values("dereference-nullable", &source(throws, "private")).is_empty());
    let assigns = "String d() { if (s == null) { return \"\"; } s = null; return h(); }";
    assert_eq!(values("dereference-nullable", &source(assigns, "private")), ["s"]);
}

fn group(pattern: &str, group: &str) -> usize {
    let source = format!(
        "class A {{ int f(String s) {{ Matcher m = Pattern.compile(\"{pattern}\").matcher(s); return m.group({group}).length(); }} }}"
    );
    values("dereference-nullable", &source).len()
}

#[test]
fn a_regex_group_that_every_match_passes_through_is_not_null() {
    assert_eq!(group("(a)(?:b|c)(?i:d)(?i)e", "1"), 0);
    assert_eq!(group("a\\\\Q(\\\\E(b)", "1"), 0);
    assert_eq!(group("[(](b)", "1"), 0);
    assert_eq!(group("(?<n>a)+", "\"n\""), 0);
    assert_eq!(group("((a)b)", "2"), 0);
    assert_eq!(group("(a)", "0"), 0);
}

#[test]
fn a_regex_group_that_a_match_can_skip_or_that_is_unknown_is_still_reported() {
    assert_eq!(group("(a)?", "1"), 1);
    assert_eq!(group("(a){0,2}", "1"), 1);
    assert_eq!(group("(a)*", "1"), 1);
    assert_eq!(group("(a)|b", "1"), 1);
    assert_eq!(group("x(?:(a)|b)", "1"), 1);
    assert_eq!(group("(?:x(a))?", "1"), 1);
    assert_eq!(group("(?=(a))", "1"), 1);
    assert_eq!(group("(a", "1"), 1);
    assert_eq!(group("(a))", "1"), 1);
    assert_eq!(group("(a)", "2"), 1);
    assert_eq!(group("(a)", "\"n\""), 1);
    assert_eq!(group("(?<n>a", "\"n\""), 1);
}

/// A library with no class: every type of the cases below is declared by the project.
struct NoLibrary;

impl JvmLibrary for NoLibrary {
    fn class_bytes(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn exists(&self, _: &str) -> bool {
        false
    }
}

fn expression_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if node.kind == "expression" {
        out.push(node.span);
    }
    node.children.iter().for_each(|child| expression_spans(child, out));
}

/// What `rule` reports for a method that returns null after `Check.stop()`, or `check.stop()` on a
/// parameter, when `check` in another file declares `Check`.
fn returned_after_a_call(rule: &str, check: &str, call: &str) -> Vec<String> {
    let caller = format!("package shop;\nimport org.jspecify.annotations.NullMarked;\n@NullMarked class Cart {{\n  String first(Check check) {{\n    {call};\n    return null;\n  }}\n}}\n");
    let caller = caller.as_str();
    let callee = format!("package shop;\n{check}\n");
    let trees = BTreeMap::from([
        ("src/shop/Cart.java".to_owned(), tree(caller)),
        ("src/shop/Check.java".to_owned(), tree(&callee)),
    ]);
    let facts = JavaTypeFacts::new(Arc::new(NoLibrary), Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new());
    let unit = SourceUnit::new("src/shop/Cart.java", AnalysisLanguage::Java, caller).expect("unit");
    let parsed = tree(caller);
    let mut spans = Vec::new();
    expression_spans(&parsed, &mut spans);
    let types = facts.facts_of(&unit, &spans, &BTreeSet::from([FactKind::Call]));
    if rule == "return-nullable" {
        return finder(rule).expect("rule")(&parsed, &types).into_iter().map(|hit| hit.value).collect();
    }
    return_missing_nullable()(&parsed, &types).into_iter().map(|_| "null".to_owned()).collect()
}

#[test]
fn a_return_after_a_method_of_another_file_that_always_throws_is_unreachable() {
    const THROWS: &str = "{ throw new IllegalStateException(); }";
    for rule in ["return-nullable", "return-missing-nullable"] {
        let after = |check: &str, call: &str| returned_after_a_call(rule, check, call);
        let in_class = |class: &str, stop: &str| after(&format!("{class} Check {{ {stop} }}"), "Check.stop()");
        assert!(in_class("class", &format!("static void stop() {THROWS}")).is_empty(), "{rule}");
        assert!(after(&format!("class Check {{ final void stop() {THROWS} }}"), "check.stop()").is_empty(), "{rule}");
        assert!(after(&format!("final class Check {{ void stop() {THROWS} }}"), "check.stop()").is_empty(), "{rule}");
        assert_eq!(in_class("class", "static void stop() { if (bad()) { throw new IllegalStateException(); } }"), ["null"]);
        assert_eq!(in_class("class", "static void stop() { if (bad()) { return; } throw new IllegalStateException(); }"), ["null"]);
        assert_eq!(
            after(&format!("class Check {{ void stop() {THROWS} }}"), "check.stop()"),
            ["null"],
            "a subclass of the declaring type could override it"
        );
    }
}
