//! The expression lints of #1281 that read what a conversion or a call gives back (#1350): `as_ref`, `to_owned`,
//! `type_id` and `sort`, and the patterns that match through a reference, run on small sources with the facts
//! written by hand.
mod fact_cases;
mod fact_support;

use fact_cases::{Case, assert_cases, calls, case, prim};
use fact_support::{of_type, refs, run, spec, ty, ty_of};
use ward_analysis_api::domain::types::{SpanFacts, TypeRef};
use ward_lang_rust::domain::fact_lints as lints;

/// The facts of a call with the notes of its target and the type it gives.
fn call_giving(declared: Option<&str>, notes: &[&str], given: Option<TypeRef>) -> SpanFacts {
    let mut facts = calls(declared, notes);
    facts.ty = given;
    facts
}

/// `{code}` where the receiver `{receiver}` has a type and the call `{call}` has the facts.
fn conversion_case(code: &str, receiver: (&str, Option<TypeRef>), call: (&str, SpanFacts), reported: bool) -> Case {
    let mut facts = vec![spec("expression", call.0, call.1)];
    facts.extend(receiver.1.map(|held| spec("expression", receiver.0, of_type(held))));
    case(code, facts, reported)
}

fn foo() -> TypeRef {
    ty("Foo")
}

/// `x{row}.{method}()` of the target notes, from a receiver of the type to a result of the type.
fn as_ref_case(row: usize, method: &str, notes: &[&str], from: Option<TypeRef>, to: Option<TypeRef>, reported: bool) -> Case {
    let (receiver, call) = (format!("x{row}"), format!("x{row}.{method}()"));
    conversion_case(&format!("let _ = {call};"), (&receiver, from), (&call, call_giving(None, notes, to)), reported)
}

#[test]
fn as_ref_and_as_mut_that_give_the_type_back_are_reported_where_the_references_do_not_grow() {
    let cases = [
        as_ref_case(0, "as_ref", &["trait-fn:AsRef"], Some(foo()), Some(foo()), true),
        as_ref_case(1, "as_mut", &["trait-fn:AsMut"], Some(foo()), Some(foo()), true),
        as_ref_case(2, "as_ref", &["trait-fn:AsRef", "other"], Some(foo()), Some(foo()), true),
        as_ref_case(3, "as_ref", &[], Some(foo()), Some(foo()), false),
        as_ref_case(4, "as_ref", &["trait-fn:Other"], Some(foo()), Some(foo()), false),
        as_ref_case(5, "as_ref", &["trait-fn:AsRef"], Some(foo()), Some(ty("Bar")), false),
        as_ref_case(6, "as_ref", &["trait-fn:AsRef"], Some(refs(2, foo())), Some(refs(1, foo())), true),
        as_ref_case(7, "as_ref", &["trait-fn:AsRef"], Some(refs(1, foo())), Some(refs(1, foo())), true),
        as_ref_case(8, "as_ref", &["trait-fn:AsRef"], Some(foo()), Some(refs(1, foo())), false),
        as_ref_case(9, "as_ref", &["trait-fn:AsRef"], None, Some(foo()), false),
        as_ref_case(10, "as_ref", &["trait-fn:AsRef"], Some(foo()), None, false),
        as_ref_case(11, "as_mut", &["trait-fn:AsRef"], Some(foo()), Some(foo()), true),
        as_ref_case(12, "to_ref", &["trait-fn:AsRef"], Some(foo()), Some(foo()), false),
    ];
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

#[test]
fn as_ref_with_an_argument_is_not_the_conversion() {
    let call = call_giving(None, &["trait-fn:AsRef"], Some(foo()));
    let cases = [conversion_case("let _ = x0.as_ref(1);", ("x0", Some(foo())), ("x0.as_ref(1)", call), false)];
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

#[test]
fn an_as_ref_that_is_the_receiver_or_an_argument_of_a_method_call_is_left_alone_but_one_of_a_call_is_not() {
    let facts = |name: &str| {
        let call = format!("{name}.as_ref()");
        vec![spec("expression", &call, call_giving(None, &["trait-fn:AsRef"], Some(foo()))), spec("expression", name, of_type(foo()))]
    };
    let cases = [
        case("let _ = a.as_ref().len();", facts("a"), false),
        case("v.push(b.as_ref());", facts("b"), false),
        case("v.push(1, c.as_ref());", facts("c"), false),
        case("g(d.as_ref());", facts("d"), true),
        case("let _ = e.as_ref();", facts("e"), true),
    ];
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

#[test]
fn an_as_ref_that_is_the_value_of_a_closure_is_left_alone_only_where_it_changes_the_references() {
    let facts = |name: &str, from: TypeRef, to: TypeRef| {
        let call = format!("{name}.as_ref()");
        vec![spec("expression", &call, call_giving(None, &["trait-fn:AsRef"], Some(to))), spec("expression", name, of_type(from))]
    };
    let cases = [
        case("let _ = |a| a.as_ref();", facts("a", foo(), foo()), true),
        case("let _ = |b| b.as_ref();", facts("b", refs(2, foo()), refs(1, foo())), false),
        case("let _ = |c| c.as_ref();", facts("c", refs(1, foo()), refs(1, foo())), true),
        case("let _ = |d| { d.as_ref() };", facts("d", refs(2, foo()), refs(1, foo())), true),
    ];
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

/// `x{row}.as_ref().map({argument})` with the receiver of the type, the `as_ref` declared by `declared` and the result of the type.
fn cloning_case(row: usize, argument: &str, from: Option<TypeRef>, declared: &str, to: Option<TypeRef>, reported: bool) -> Case {
    let (receiver, converted) = (format!("x{row}"), format!("x{row}.as_ref()"));
    let code = format!("{converted}.map({argument})");
    let mut facts = vec![spec("expression", &converted, calls(Some(declared), &[]))];
    facts.extend(from.map(|held| spec("expression", &receiver, of_type(held))));
    facts.extend(to.map(|held| spec("expression", &code, of_type(held))));
    case(&format!("let _ = {code};"), facts, reported)
}

fn option_of(inner: &str) -> TypeRef {
    ty_of("Option", vec![ty(inner)])
}

#[test]
fn a_map_of_clone_on_as_ref_is_reported_for_the_arguments_that_only_clone() {
    let held = || Some(option_of("A"));
    let arguments = [
        ("Clone::clone", true),
        ("String::clone", true),
        ("std::clone::Clone::clone", true),
        ("|v| v.clone()", true),
        ("|v|v.clone()", true),
        ("|item_1| item_1.clone()", true),
        ("clone", false),
        ("Clone::cloned", false),
        ("Clone::clone_from", false),
        ("|v| w.clone()", false),
        ("|v| v.cloned()", false),
        ("|v| v", false),
        ("|&v| v.clone()", false),
        ("|v: &A| v.clone()", false),
        ("|| x.clone()", false),
    ];
    let cases: Vec<Case> = arguments.into_iter().enumerate().map(|(row, (argument, reported))| cloning_case(row, argument, held(), "Option", held(), reported)).collect();
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

#[test]
fn a_map_of_clone_on_as_ref_is_reported_for_an_option_or_a_result_that_gives_its_own_type_back() {
    let option = || Some(option_of("A"));
    let cases = [
        cloning_case(0, "Clone::clone", option(), "Option", option(), true),
        cloning_case(1, "Clone::clone", Some(ty_of("Result", vec![ty("A"), ty("E")])), "Result", Some(ty_of("Result", vec![ty("A"), ty("E")])), true),
        cloning_case(2, "Clone::clone", Some(refs(2, option_of("A"))), "Option", option(), true),
        cloning_case(3, "Clone::clone", option(), "Vec", option(), false),
        cloning_case(4, "Clone::clone", option(), "Option", Some(option_of("B")), false),
        cloning_case(5, "Clone::clone", option(), "Option", None, false),
        cloning_case(6, "Clone::clone", None, "Option", option(), false),
    ];
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

#[test]
fn a_map_of_clone_is_reported_only_on_as_ref_and_only_with_one_argument() {
    let held = || Some(option_of("A"));
    let mut rows = vec![("x0.as_mut().map(Clone::clone)", "x0.as_mut()", false), ("x1.as_ref(1).map(Clone::clone)", "x1.as_ref(1)", false), ("x2.as_ref().and_then(Clone::clone)", "x2.as_ref()", false), ("x3.as_ref().map(Clone::clone, Clone::clone)", "x3.as_ref()", false), ("x4.as_ref().map()", "x4.as_ref()", false)];
    rows.push(("x5.as_ref().map(Clone::clone)", "x5.as_ref()", true));
    let cases: Vec<Case> = rows
        .into_iter()
        .enumerate()
        .map(|(row, (code, converted, reported))| {
            let mut facts = vec![spec("expression", converted, calls(Some("Option"), &[])), spec("expression", &format!("x{row}"), of_type(option_of("A")))];
            facts.push(spec("expression", code, of_type(held().expect("held"))));
            case(&format!("let _ = {code};"), facts, reported)
        })
        .collect();
    assert_cases(&*lints::useless_asref("m".to_owned()), &cases);
}

/// `c{row}.{method}` given the notes of its target and the type it gives.
fn owned_case(row: usize, method: &str, notes: &[&str], given: Option<TypeRef>, reported: bool) -> Case {
    let call = format!("c{row}.{method}");
    let facts = vec![spec("expression", &call, call_giving(Some("Cow"), notes, given))];
    case(&format!("let _ = {call};"), facts, reported)
}

#[test]
fn to_owned_of_the_trait_that_gives_a_cow_is_reported() {
    let cow = || Some(ty_of("Cow", vec![ty("str")]));
    let cases = [
        owned_case(0, "to_owned()", &["trait-fn:ToOwned"], cow(), true),
        owned_case(1, "to_owned()", &["trait-fn:ToOwned"], Some(ty("Cow")), true),
        owned_case(2, "to_owned()", &["trait-fn:ToOwned"], Some(ty("String")), false),
        owned_case(3, "to_owned()", &[], cow(), false),
        owned_case(4, "to_owned()", &["trait-fn:Clone"], cow(), false),
        owned_case(5, "to_owned()", &["trait-fn:ToOwned"], None, false),
        owned_case(6, "to_owned(1)", &["trait-fn:ToOwned"], cow(), false),
        owned_case(7, "to_string()", &["trait-fn:ToOwned"], cow(), false),
    ];
    assert_cases(&*lints::suspicious_to_owned("m".to_owned()), &cases);
}

#[test]
fn to_owned_with_no_call_target_is_not_reported() {
    let cases = [case("let _ = c.to_owned();", vec![spec("expression", "c.to_owned()", of_type(ty("Cow")))], false)];
    assert_cases(&*lints::suspicious_to_owned("m".to_owned()), &cases);
}

fn dynamic_box() -> TypeRef {
    ty_of("Box", vec![ty("dyn Any")])
}

/// `b{row}.{method}` whose receiver has the type and whose target has the notes.
fn type_id_case(row: usize, method: &str, receiver: Option<TypeRef>, notes: &[&str], reported: bool) -> Case {
    let call = format!("b{row}.{method}");
    conversion_case(&format!("let _ = {call};"), (&format!("b{row}"), receiver), (&call, calls(None, notes)), reported)
}

#[test]
fn type_id_on_a_box_of_a_trait_object_is_reported() {
    let any = &["trait-fn:Any"];
    let cases = [
        type_id_case(0, "type_id()", Some(dynamic_box()), any, true),
        type_id_case(1, "type_id()", Some(refs(1, dynamic_box())), any, true),
        type_id_case(2, "type_id()", Some(ty_of("Box", vec![ty("Foo")])), any, false),
        type_id_case(3, "type_id()", Some(ty("Box")), any, false),
        type_id_case(4, "type_id()", Some(ty_of("Rc", vec![ty("dyn Any")])), any, false),
        type_id_case(5, "type_id()", Some(dynamic_box()), &[], false),
        type_id_case(6, "type_id()", Some(dynamic_box()), &["trait-fn:Other"], false),
        type_id_case(7, "type_id()", None, any, false),
        type_id_case(8, "type_id(1)", Some(dynamic_box()), any, false),
        type_id_case(9, "id()", Some(dynamic_box()), any, false),
    ];
    assert_cases(&*lints::type_id_on_box("m".to_owned()), &cases);
}

/// `v{row}.{method}` declared by `declared`, whose receiver has the type.
fn sort_case(row: usize, method: &str, declared: &str, receiver: Option<TypeRef>, reported: bool) -> Case {
    let call = format!("v{row}.{method}");
    conversion_case(&format!("let _ = {call};"), (&format!("v{row}"), receiver), (&call, calls(Some(declared), &[])), reported)
}

fn vec_of(element: TypeRef) -> Option<TypeRef> {
    Some(ty_of("Vec", vec![element]))
}

#[test]
fn sort_on_a_sequence_of_primitives_is_reported_for_every_shape_of_primitives() {
    let sized = |element| ty_of("[; 4]", vec![element]);
    let cases = [
        sort_case(0, "sort()", "[]", vec_of(prim("u32")), true),
        sort_case(1, "sort()", "[]", Some(ty_of("[]", vec![prim("u32")])), true),
        sort_case(2, "sort()", "[]", Some(sized(prim("u32"))), true),
        sort_case(3, "sort()", "[]", Some(refs(1, ty_of("[]", vec![prim("char")]))), true),
        sort_case(4, "sort()", "[]", vec_of(refs(1, prim("str"))), true),
        sort_case(5, "sort()", "[]", vec_of(ty_of("&mut", vec![prim("u8")])), true),
        sort_case(6, "sort()", "[]", vec_of(ty_of("(,)", vec![prim("u8"), prim("bool")])), true),
        sort_case(7, "sort()", "[]", vec_of(ty("()")), true),
        sort_case(8, "sort()", "[]", vec_of(ty_of("[]", vec![prim("u8")])), true),
        sort_case(9, "sort()", "[]", vec_of(sized(prim("u8"))), true),
        sort_case(10, "sort()", "[]", vec_of(ty("String")), false),
        sort_case(11, "sort()", "[]", vec_of(ty_of("(,)", vec![prim("u8"), ty("String")])), false),
        sort_case(12, "sort()", "[]", vec_of(refs(1, ty("Foo"))), false),
        sort_case(13, "sort()", "[]", vec_of(ty_of("Box", vec![prim("u8")])), false),
        sort_case(14, "sort()", "[]", vec_of(ty("Foo")), false),
        sort_case(15, "sort()", "[]", Some(ty("Vec")), false),
        sort_case(16, "sort()", "[]", Some(ty_of("HashSet", vec![prim("u8")])), false),
        sort_case(17, "sort()", "[]", Some(ty_of("Vec", vec![ty_of("[]", vec![ty("Foo")])])), false),
        sort_case(18, "sort()", "Vec", vec_of(prim("u8")), false),
        sort_case(19, "sort()", "[]", None, false),
        sort_case(20, "sort(1)", "[]", vec_of(prim("u8")), false),
        sort_case(21, "sort_by_key()", "[]", vec_of(prim("u8")), false),
        sort_case(22, "sort_unstable()", "[]", vec_of(prim("u8")), false),
    ];
    assert_cases(&*lints::stable_sort_primitive("m".to_owned()), &cases);
}

#[test]
fn sort_with_no_call_target_is_not_reported() {
    let facts = vec![spec("expression", "v", of_type(ty_of("Vec", vec![prim("u8")])))];
    assert_cases(&*lints::stable_sort_primitive("m".to_owned()), &[case("let _ = v.sort();", facts, false)]);
}

fn noted(note: &str) -> SpanFacts {
    SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

/// The lines of the patterns that the facts note as matched through a reference, in `source`.
fn mismatches(source: &str, patterns: &[(&str, &str)]) -> Vec<usize> {
    let specs: Vec<_> = patterns.iter().map(|(written, note)| spec("patternWithoutRange", written, noted(note))).collect();
    run(&*lints::pattern_type_mismatch("m".to_owned()), source, &specs)
}

#[test]
fn a_pattern_matched_through_a_reference_is_reported_wherever_a_binding_starts() {
    let source = "fn f(Some(a0): X) {\n    let Some(a1) = y;\n    let _ = |Some(a2)| 1;\n    for Some(a3) in it {}\n    if let Some(a4) = y {}\n    while let Some(a5) = y {}\n    let Some(a6) = y else { return };\n}\n";
    let patterns: Vec<(String, &str)> = (0..=6).map(|row| (format!("Some(a{row})"), "pattern:ref")).collect();
    let refs: Vec<(&str, &str)> = patterns.iter().map(|(written, note)| (written.as_str(), *note)).collect();
    assert_eq!(mismatches(source, &refs), [1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn only_a_note_that_starts_with_pattern_ref_marks_a_pattern() {
    let source = "fn f() {\n    let Some(a0) = y;\n    let Some(a1) = y;\n    let Some(a2) = y;\n    let Some(a3) = y;\n}\n";
    let patterns = [("Some(a0)", "pattern:ref"), ("Some(a1)", "pattern:ref-mut"), ("Some(a2)", "pattern:other"), ("Some(a3)", "ref")];
    assert_eq!(mismatches(source, &patterns), [2, 3]);
}

#[test]
fn of_the_nested_patterns_of_one_pattern_only_the_first_that_is_matched_through_a_reference_is_reported() {
    let source = "fn f() {\n    let (Some(a0), Some(b0)) = y;\n    let (Some(a1), Some(b1)) = y;\n    let (Some(a2), (Some(b2), c2)) = y;\n    let (a3, Some(b3)) = y;\n}\n";
    let patterns = [
        ("(Some(a0),Some(b0))", "pattern:ref"),
        ("Some(a0)", "pattern:ref"),
        ("Some(a1)", "pattern:ref"),
        ("Some(b1)", "pattern:ref"),
        ("Some(b2)", "pattern:ref"),
        ("(Some(b2),c2)", "pattern:ref"),
        ("Some(b3)", "pattern:ref"),
    ];
    assert_eq!(mismatches(source, &patterns), [2, 3, 4, 5]);
}

#[test]
fn of_the_arms_of_a_match_only_the_first_that_is_matched_through_a_reference_is_reported() {
    let source = "fn f() {\n    match y {\n        Some(a0) => 1,\n        Some(b0) => 2,\n        None => 3,\n    }\n    match y {\n        Some(a1) => 1,\n        Some(b1) => 2,\n    }\n    match y {\n        Some(a2) => 1,\n        None => 2,\n    }\n}\n";
    let patterns = [("Some(a0)", "pattern:ref"), ("Some(b0)", "pattern:ref"), ("Some(b1)", "pattern:ref"), ("None", "other")];
    assert_eq!(mismatches(source, &patterns), [3, 9]);
}

#[test]
fn a_note_on_a_node_inside_a_pattern_that_is_no_pattern_marks_nothing() {
    let source = "fn f() {\n    let Some(a0) = y;\n    let Some(a1) = y;\n}\n";
    let specs = vec![spec("pathInExpression", "Some", noted("pattern:ref")), spec("patternWithoutRange", "Some(a1)", noted("pattern:ref"))];
    assert_eq!(run(&*lints::pattern_type_mismatch("m".to_owned()), source, &specs), [3]);
}
