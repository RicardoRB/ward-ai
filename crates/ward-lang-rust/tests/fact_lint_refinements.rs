//! The refinements of the rules that suggest a standard method (#1327), the full-range slicing lint and the
//! integer comparison lints, run through `matches_typed` on small sources with the facts written by hand.
mod fact_cases;
mod fact_support;

use fact_cases::{Case, assert_cases, calls, case, prim};
use fact_support::{of_type, refs, spec, ty, ty_of};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{CallTarget, FactKind, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::fact_lints::{
    self as lints, BOOL_ASSERT, CLAMP_BOUNDS, GET_THEN_CHECK, INSTANT_ELAPSED, IO_AMOUNT, PEEKABLE_BINDING, Refine,
};

const MESSAGE: &str = "use {method}";

/// A shape check that matches every node of the kinds, so the refinement alone decides.
struct EveryNode {
    kinds: Vec<&'static str>,
}

fn walk(node: &SyntaxNode, kinds: &[&str], found: &mut Vec<RuleMatch>) {
    if kinds.contains(&node.kind.as_str()) {
        found.push(RuleMatch::at(node.span, MESSAGE));
    }
    node.children.iter().for_each(|child| walk(child, kinds, found));
}

impl RuleCheck for EveryNode {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        walk(root, &self.kinds, &mut found);
        found
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.kinds.iter().map(|kind| (*kind).to_owned()).collect()
    }
}

fn refined_check(refine: Refine, kinds: &[&'static str], typed: bool) -> Box<dyn RuleCheck> {
    lints::refined(Box::new(EveryNode { kinds: kinds.to_vec() }), refine, typed)
}

/// What the check reports in `source`, given the facts of the specs: the matches with their messages.
fn matches_of(check: &dyn RuleCheck, source: &str, specs: &[fact_support::Spec], typed: bool) -> Vec<RuleMatch> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let mut facts = std::collections::BTreeMap::new();
    for (kind, written, known) in specs {
        let wanted: String = written.split_whitespace().collect();
        let mut nodes = Vec::new();
        find_spelled(&tree, kind, &wanted, &mut nodes);
        assert!(!nodes.is_empty(), "no {kind} spelled {wanted}");
        nodes.into_iter().for_each(|node| {
            facts.insert(UnitTypeFacts::key(&node.span), known.clone());
        });
    }
    let types = UnitTypeFacts::new(facts);
    if typed { check.matches_typed(&tree, &unit, &types) } else { check.matches(&tree, &unit) }
}

fn find_spelled<'a>(node: &'a SyntaxNode, kind: &str, wanted: &str, found: &mut Vec<&'a SyntaxNode>) {
    let spelled: String = ward_lang_rust::domain::trees::text(node).split_whitespace().collect();
    if node.kind == kind && spelled == wanted {
        found.push(node);
    }
    node.children.iter().for_each(|part| find_spelled(part, kind, wanted, found));
}

fn noted_target(name: &str, returns: Option<TypeRef>, notes: &[&str]) -> SpanFacts {
    let target = CallTarget { name: name.to_owned(), return_type: returns, annotations: notes.iter().map(|note| (*note).to_owned()).collect(), ..CallTarget::default() };
    SpanFacts { call: Some(Box::new(target)), ..SpanFacts::default() }
}

fn result_of(inner: TypeRef) -> TypeRef {
    ty_of("Result", vec![inner])
}

// ---- GET_THEN_CHECK ----

fn lookup_case(row: usize, code: &str, held: Option<TypeRef>, reported: bool) -> Case {
    let facts = held.map(|held| spec("expression", &format!("m{row}"), of_type(held))).into_iter().collect();
    case(&code.replace("{row}", &row.to_string()), facts, reported)
}

#[test]
fn a_get_then_check_is_reported_only_on_a_standard_map_or_set() {
    let rows = [
        ("let _ = m{row}.get(k).is_some();", Some(ty("HashMap")), true),
        ("let _ = m{row}.get(k).is_none();", Some(ty("BTreeMap")), true),
        ("let _ = m{row}.get(k).is_some();", Some(ty("HashSet")), true),
        ("let _ = m{row}.get(k).is_some();", Some(ty("BTreeSet")), true),
        ("let _ = m{row}.get(k).is_some();", Some(ty("Vec")), false),
        ("let _ = m{row}.get(k).is_some();", Some(ty("[]")), false),
        ("let _ = m{row}.get(k).is_some();", Some(ty("[;3]")), false),
        ("let _ = m{row}.get(k).is_some();", Some(refs(2, ty("HashMap"))), true),
        ("let _ = m{row}.get(k).is_some();", Some(ty("Foo")), false),
        ("let _ = m{row}.get(k).is_some();", Some(ty("[3]")), false),
        ("let _ = m{row}.get(k).is_some();", None, false),
        ("let _ = m{row}.fetch(k).is_some();", Some(ty("HashMap")), false),
        ("let _ = m{row}.get(k, j).is_some();", Some(ty("HashMap")), false),
        ("let _ = m{row}.get().is_some();", Some(ty("HashMap")), false),
        ("let _ = m{row}.get(k).is_ok();", Some(ty("HashMap")), false),
        ("let _ = m{row}.get(k).is_some(1);", Some(ty("HashMap")), false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, held, reported))| lookup_case(row, code, held, reported)).collect();
    assert_cases(&*refined_check(GET_THEN_CHECK, &["expression"], true), &cases);
}

#[test]
fn a_get_then_check_names_the_method_that_tests_membership_for_its_receiver() {
    let names = [("HashMap", "contains_key"), ("BTreeMap", "contains_key"), ("HashSet", "contains"), ("BTreeSet", "contains")];
    for (held, method) in names {
        let specs = [spec("expression", "m", of_type(ty(held)))];
        let found = matches_of(&*refined_check(GET_THEN_CHECK, &["expression"], true), "fn f() { let _ = m.get(k).is_some(); }", &specs, true);
        assert_eq!(found.len(), 1, "{held}");
        assert_eq!(found[0].message, format!("use {method}"), "{held}");
        assert_eq!(found[0].certainty, Certainty::High);
    }
}

// ---- BOOL_ASSERT ----

#[test]
fn an_assert_against_a_bool_literal_is_reported_when_the_other_operand_is_a_bool() {
    let bool_facts = |name: &str, held: TypeRef| spec("expression", name, of_type(held));
    let cases = [
        case("assert_eq!(a0, true);", vec![bool_facts("a0", prim("bool"))], true),
        case("assert_eq!(true, a1);", vec![bool_facts("a1", prim("bool"))], true),
        case("assert_ne!(a2, false);", vec![bool_facts("a2", prim("bool"))], true),
        case("assert_eq!(a3, true);", vec![bool_facts("a3", prim("u8"))], false),
        case("assert_eq!(true, a4);", vec![bool_facts("a4", prim("u8"))], false),
        case("assert_eq!(a5, true);", Vec::new(), false),
        case("assert_eq!(a6, truthy);", vec![bool_facts("a6", prim("bool")), bool_facts("truthy", prim("u8"))], false),
        case("assert_eq!(a7, (true));", vec![bool_facts("a7", prim("bool"))], true),
        case("assert_eq!(a8);", vec![bool_facts("a8", prim("bool"))], false),
        case("f(assert_eq!(a9, true));", vec![bool_facts("a9", prim("bool"))], false),
        case("a10.is_some();", vec![bool_facts("a10", prim("bool"))], false),
    ];
    assert_cases(&*refined_check(BOOL_ASSERT, &["macroInvocationSemi", "macroInvocation", "expression"], true), &cases);
}

// ---- INSTANT_ELAPSED ----

#[test]
fn a_subtraction_from_instant_now_is_reported_when_the_other_operand_is_an_instant() {
    let held = |row: usize, held: TypeRef| spec("expression", &format!("t{row}"), of_type(held));
    let cases = [
        case("let _ = Instant::now() - t0;", vec![held(0, ty("Instant"))], true),
        case("let _ = std::time::Instant::now() - t1;", vec![held(1, ty("Instant"))], true),
        case("let _ = Instant::now() - t2;", vec![held(2, refs(2, ty("Instant")))], true),
        case("let _ = Instant::now() + t3;", vec![held(3, ty("Instant"))], false),
        case("let _ = Instant::now() * t4;", vec![held(4, ty("Instant"))], false),
        case("let _ = Instant::now() - t5;", vec![held(5, ty("Duration"))], false),
        case("let _ = Instant::now() - t6;", Vec::new(), false),
        case("let _ = Instant::now(1) - t7;", vec![held(7, ty("Instant"))], false),
        case("let _ = Instant::new() - t8;", vec![held(8, ty("Instant"))], false),
        case("let _ = Clock::now() - t9;", vec![held(9, ty("Instant"))], false),
        case("let _ = now() - t10;", vec![held(10, ty("Instant"))], false),
        case("let _ = Instant - t11;", vec![held(11, ty("Instant"))], false),
        case("let _ = start - t12;", vec![held(12, ty("Instant"))], false),
    ];
    assert_cases(&*refined_check(INSTANT_ELAPSED, &["expression"], true), &cases);
}

// ---- IO_AMOUNT ----

fn io_case(row: usize, code: &str, call: &str, target: Option<SpanFacts>, reported: bool) -> Case {
    let spelled = call.replace("{row}", &row.to_string());
    let facts = target.map(|known| spec("expression", &spelled, known)).into_iter().collect();
    case(&code.replace("{row}", &row.to_string()), facts, reported)
}

#[test]
fn a_dropped_io_read_or_write_is_reported_only_for_the_io_traits_that_return_a_byte_count() {
    let usize_result = || Some(result_of(prim("usize")));
    let read = |note: &str| Some(noted_target("read", usize_result(), &[note]));
    let write = |note: &str| Some(noted_target("write", usize_result(), &[note]));
    let rows = [
        ("r{row}.read(buf)?;", "r{row}.read(buf)", read("trait-fn:Read"), true),
        ("w{row}.write(buf)?;", "w{row}.write(buf)", write("trait-fn:Write"), true),
        ("r{row}.read(buf).unwrap();", "r{row}.read(buf)", read("trait-fn:Read"), true),
        ("w{row}.write(buf).expect(\"x\");", "w{row}.write(buf)", write("trait-fn:Write"), true),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", read("trait-fn:Write"), false),
        ("w{row}.write(buf)?;", "w{row}.write(buf)", write("trait-fn:Read"), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", read("other"), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", Some(noted_target("read", usize_result(), &[])), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", Some(noted_target("flush", usize_result(), &["trait-fn:Read"])), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", Some(noted_target("read", Some(result_of(prim("u8"))), &["trait-fn:Read"])), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", Some(noted_target("read", Some(ty("Result")), &["trait-fn:Read"])), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", Some(noted_target("read", None, &["trait-fn:Read"])), false),
        ("r{row}.read(buf)?;", "r{row}.read(buf)", None, false),
        ("r{row}.flush(buf)?;", "r{row}.flush(buf)", read("trait-fn:Read"), false),
        ("r{row}.read(buf).map(f);", "r{row}.read(buf)", read("trait-fn:Read"), false),
        ("let _ = r{row}.read(buf)?;", "r{row}.read(buf)", read("trait-fn:Read"), false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, call, target, reported))| io_case(row, code, call, target, reported)).collect();
    assert_cases(&*refined_check(IO_AMOUNT, &["expressionStatement", "expression"], true), &cases);
}

// ---- PEEKABLE_BINDING ----

#[test]
fn a_peekable_binding_is_reported_only_when_the_value_is_the_peekable_itself() {
    let value = |row: usize, held: TypeRef| spec("expression", &format!("s{row}.peekable()"), of_type(held));
    let cases = [
        case("let it0 = s0.peekable();", vec![value(0, ty("Peekable"))], true),
        case("let it1: P = s1.peekable();", vec![value(1, ty("Peekable"))], true),
        case("let it2 = s2.peekable();", vec![value(2, ty("Pin"))], false),
        case("let it3 = s3.peekable();", vec![value(3, ty_of("Box", vec![ty("Peekable")]))], false),
        case("let it4 = s4.peekable();", Vec::new(), false),
        case("let it5;", Vec::new(), false),
        case("s6.peekable();", vec![value(6, ty("Peekable"))], false),
    ];
    assert_cases(&*refined_check(PEEKABLE_BINDING, &["letStatement", "expression"], true), &cases);
}

// ---- CLAMP_BOUNDS ----

fn clamp_case(row: usize, code: &str, reported: bool) -> Case {
    case(&format!("let _ = v{row}.{code};"), Vec::new(), reported)
}

#[test]
fn a_max_then_min_is_a_clamp_only_when_both_bounds_are_literals_in_order_and_the_shape_is_exact() {
    let rows = [
        ("max(0).min(10)", true),
        ("min(10).max(0)", true),
        ("max(3).min(3)", true),
        ("max(10).min(0)", false),
        ("min(0).max(10)", false),
        ("max(-5).min(-1)", true),
        ("max(-1).min(-5)", false),
        ("max(0.5).min(1e3)", true),
        ("max(1e3).min(0.5)", false),
        ("max(0).min(1.5)", false),
        ("max(a).min(10)", false),
        ("max(0).min(b)", false),
        ("max(1).max(2)", false),
        ("min(1).min(2)", false),
        ("pow(2).min(10)", false),
        ("max(0).pow(10)", false),
        ("max(0, 1).min(10)", false),
        ("max().min(10)", false),
        ("max(0).min(1, 2)", false),
        ("max(0).min()", false),
        ("max(0).min(10).abs()", true),
        ("max(0.5).min(1.5f64)", true),
        ("max(1.0f32).min(2.0f64)", true),
        ("max(1.6).min(1.5f64)", false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, reported))| clamp_case(row, code, reported)).collect();
    let check = refined_check(CLAMP_BOUNDS, &["expression"], false);
    assert_eq!(reported_untyped(&*check, &cases), cases.iter().map(|each| each.reported).collect::<Vec<_>>());
}

/// Whether the untyped check reports each case, run together as the statements of one function.
fn reported_untyped(check: &dyn RuleCheck, cases: &[Case]) -> Vec<bool> {
    let body: String = cases.iter().map(|each| format!("    {}\n", each.code)).collect();
    let found = matches_of(check, &format!("fn f() {{\n{body}}}\n"), &[], false);
    let lines: Vec<usize> = found.iter().filter_map(|each| each.span.map(|span| span.start_line())).collect();
    (0..cases.len()).map(|row| lines.contains(&(row + 2))).collect()
}

// ---- Refined ----

#[test]
fn a_refined_check_reads_the_facts_only_when_typed_and_reports_nothing_without_them() {
    let typed = refined_check(GET_THEN_CHECK, &["expression"], true);
    let plain = refined_check(CLAMP_BOUNDS, &["expression"], false);
    assert_eq!(plain.needs(), FactNeed::none());
    assert_ne!(typed.needs(), FactNeed::none());
    assert!(typed.needs().node_kinds.contains("expression"));
    assert_eq!(typed.node_kinds(), BTreeSet::from(["expression".to_owned()]));
    let specs = [spec("expression", "m", of_type(ty("HashMap")))];
    let source = "fn f() { let _ = m.get(k).is_some(); }";
    assert!(matches_of(&*typed, source, &specs, false).is_empty());
    assert_eq!(matches_of(&*typed, source, &specs, true).len(), 1);
}

#[test]
fn a_match_found_deep_in_the_tree_is_refined_and_a_match_without_a_span_is_dropped() {
    let check = refined_check(GET_THEN_CHECK, &["expression"], true);
    let specs = [spec("expression", "m", of_type(ty("HashMap")))];
    let found = matches_of(&*check, "fn f() { if cond { let _ = !m.get(k).is_some(); } }", &specs, true);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, "use contains_key");
    let spanless = lints::refined(Box::new(Spanless), GET_THEN_CHECK, true);
    assert!(matches_of(&*spanless, "fn f() { let _ = m.get(k).is_some(); }", &specs, true).is_empty());
}

struct Spanless;

impl RuleCheck for Spanless {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        vec![RuleMatch { span: None, ..RuleMatch::at(root.span, "x") }]
    }
}

#[test]
fn the_verdict_of_a_flag_is_accept_or_reject() {
    assert_eq!(lints::Verdict::when(true), lints::Verdict::Accept);
    assert_eq!(lints::Verdict::when(false), lints::Verdict::Reject);
}

// ---- redundant_slicing ----

#[test]
fn a_full_range_borrow_of_a_shared_slice_or_str_reference_is_reported_when_the_type_is_unchanged() {
    let both = |row: usize, outer: Option<TypeRef>, inner: Option<TypeRef>, borrowed: &str| {
        let mut facts: Vec<fact_support::Spec> = outer.map(|held| spec("expression", &format!("&x{row}{borrowed}"), of_type(held))).into_iter().collect();
        facts.extend(inner.map(|held| spec("expression", &format!("x{row}"), of_type(held))));
        facts
    };
    let slice = || refs(1, ty("[]"));
    let string = || refs(1, ty("str"));
    let cases = [
        case("let _ = &x0[..];", both(0, Some(slice()), Some(slice()), "[..]"), true),
        case("let _ = &x1[..];", both(1, Some(string()), Some(string()), "[..]"), true),
        case("let _ = &x2[..];", both(2, Some(slice()), Some(string()), "[..]"), false),
        case("let _ = &x3[..];", both(3, Some(ty_of("&mut", vec![ty("[]")])), Some(ty_of("&mut", vec![ty("[]")])), "[..]"), false),
        case("let _ = &x4[..];", both(4, Some(refs(2, ty("[]"))), Some(refs(2, ty("[]"))), "[..]"), false),
        case("let _ = &x5[..];", both(5, Some(ty("Vec")), Some(ty("Vec")), "[..]"), false),
        case("let _ = &x6[..];", both(6, Some(refs(1, ty("Foo"))), Some(refs(1, ty("Foo"))), "[..]"), false),
        case("let _ = &x7[..];", both(7, None, Some(slice()), "[..]"), false),
        case("let _ = &x8[..];", both(8, Some(slice()), None, "[..]"), false),
        case("let _ = &x9[1..];", both(9, Some(slice()), Some(slice()), "[1..]"), false),
        case("let _ = &x10[..2];", both(10, Some(slice()), Some(slice()), "[..2]"), false),
        case("let _ = &x11[0];", both(11, Some(slice()), Some(slice()), "[0]"), false),
        case("let _ = &x12[..=2];", both(12, Some(slice()), Some(slice()), "[..=2]"), false),
        case("let _ = x13[..];", both(13, None, Some(slice()), "[..]"), false),
        case("let _ = *x15[..];", vec![spec("expression", "*x15[..]", of_type(slice())), spec("expression", "x15", of_type(slice()))], false),
        case("let _ = !x16[..];", vec![spec("expression", "!x16[..]", of_type(slice())), spec("expression", "x16", of_type(slice()))], false),
        case("let _ = &mut x14[..];", vec![spec("expression", "&mutx14[..]", of_type(slice())), spec("expression", "x14", of_type(slice()))], false),
    ];
    assert_cases(&*lints::redundant_slicing("m".to_owned()), &cases);
}

// ---- invalid_upcast_comparisons (largest) ----

fn upcast_case(row: usize, from: &str, to: &str, comparison: &str, reported: bool) -> Case {
    let cast = format!("a{row} as {to}");
    let code = comparison.replace("{cast}", &format!("({cast})"));
    let facts = vec![spec("expression", &format!("a{row}"), of_type(prim(from))), spec("expression", &cast, of_type(prim(to)))];
    case(&format!("let _ = {};", code), facts, reported)
}

#[test]
fn a_comparison_of_a_widened_integer_with_a_constant_above_the_source_range_is_reported() {
    let rows = [
        ("u8", "u32", "{cast} > 255", false),
        ("u8", "u32", "{cast} > 256", true),
        ("u8", "u32", "{cast} <= 300", true),
        ("u8", "u32", "300 < {cast}", true),
        ("u8", "u32", "255 < {cast}", false),
        ("u8", "i16", "{cast} == 256", true),
        ("u8", "i16", "{cast} != 255", false),
        ("u16", "u64", "{cast} > 65535", false),
        ("u16", "u64", "{cast} >= 65536", true),
        ("u32", "u64", "{cast} > 4294967295", false),
        ("u32", "u64", "{cast} > 4294967296", true),
        ("u64", "u128", "{cast} > 18446744073709551615", false),
        ("u64", "u128", "{cast} > 18446744073709551616", true),
        ("i8", "i32", "{cast} > 127", false),
        ("i8", "i32", "{cast} > 128", true),
        ("i16", "i64", "{cast} > 32767", false),
        ("i16", "i64", "{cast} > 32768", true),
        ("i32", "i64", "{cast} > 2147483647", false),
        ("i32", "i64", "{cast} > 2147483648", true),
        ("i64", "i128", "{cast} > 9223372036854775807", false),
        ("i64", "i128", "{cast} > 9223372036854775808", true),
        ("u8", "u32", "{cast} + 300", false),
        ("u8", "u32", "{cast} > 1_000u32", true),
        ("u8", "u32", "{cast} > limit", false),
        ("i8", "u32", "{cast} > 300", false),
        ("u32", "u32", "{cast} > 300", false),
        ("u32", "u32", "{cast} > 5000000000", false),
        ("i32", "i32", "{cast} > 2147483648", false),
        ("i32", "u32", "{cast} > 5000000000", false),
        ("u32", "u8", "{cast} > 300", false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (from, to, code, reported))| upcast_case(row, from, to, code, reported)).collect();
    assert_cases(&*lints::invalid_upcast_comparisons("m".to_owned()), &cases);
}

// ---- by_ref_peekable_peek ----

fn iterator_note() -> SpanFacts {
    SpanFacts { annotations: vec!["trait:Iterator".to_owned()], ..SpanFacts::default() }
}

#[test]
fn a_peek_of_a_peekable_of_by_ref_is_reported_only_for_a_receiver_noted_as_an_iterator() {
    let facts = |row: usize, known: SpanFacts| vec![spec("expression", &format!("it{row}"), known)];
    let other = SpanFacts { annotations: vec!["trait:Other".to_owned()], ..SpanFacts::default() };
    let cases = [
        case("let _ = it0.by_ref().peekable().peek();", facts(0, iterator_note()), true),
        case("let _ = it1.by_ref().peekable().peek();", facts(1, other), false),
        case("let _ = it2.by_ref().peekable().peek();", facts(2, of_type(ty("Iter"))), false),
        case("let _ = it3.by_ref().peekable().peek();", Vec::new(), false),
        case("let _ = it4.by_ref().peekable().peek(1);", facts(4, iterator_note()), false),
        case("let _ = it5.by_ref().peekable(1).peek();", facts(5, iterator_note()), false),
        case("let _ = it6.by_ref(1).peekable().peek();", facts(6, iterator_note()), false),
        case("let _ = it7.by_ref().peekable().next();", facts(7, iterator_note()), false),
        case("let _ = it8.by_ref().fuse().peek();", facts(8, iterator_note()), false),
        case("let _ = it9.iter().peekable().peek();", facts(9, iterator_note()), false),
        case("let _ = it10.peekable().peek();", facts(10, iterator_note()), false),
    ];
    assert_cases(&*lints::by_ref_peekable_peek("m".to_owned()), &cases);
}

// ---- unit_arg ----

fn takes(parameters: &[&str]) -> SpanFacts {
    let target = CallTarget { parameters: parameters.iter().map(|name| ty(name)).collect(), ..CallTarget::default() };
    SpanFacts { call: Some(Box::new(target)), ..SpanFacts::default() }
}

#[test]
fn an_argument_of_the_unit_type_is_reported_unless_the_parameter_takes_a_unit_or_it_is_written_as_one() {
    let call_facts = |call: &str, parameters: &[&str], argument: &str, held: Option<TypeRef>| {
        let mut facts = vec![spec("expression", call, takes(parameters))];
        facts.extend(held.map(|held| spec("expression", argument, of_type(held))));
        facts
    };
    let unit = || Some(ty("()"));
    let cases = [
        case("f0(g0());", call_facts("f0(g0())", &["u8"], "g0()", unit()), true),
        case("f1(g1());", call_facts("f1(g1())", &["()"], "g1()", unit()), false),
        case("f2(());", call_facts("f2(())", &["u8"], "()", unit()), false),
        case("f3(g3());", call_facts("f3(g3())", &["u8"], "g3()", Some(ty("u8"))), false),
        case("f4(g4());", call_facts("f4(g4())", &["u8"], "g4()", None), false),
        case("f5(a5, g5());", call_facts("f5(a5, g5())", &["()", "u8"], "g5()", unit()), true),
        case("f6(g6(), a6);", call_facts("f6(g6(), a6)", &["()", "u8"], "g6()", unit()), false),
        case("x7.f7(g7());", call_facts("x7.f7(g7())", &["u8"], "g7()", unit()), true),
        case("f8(g8());", vec![spec("expression", "g8()", of_type(ty("()")))], false),
        case("f9(g9());", vec![spec("expression", "f9(g9())", calls(None, &[])), spec("expression", "g9()", of_type(ty("()")))], true),
    ];
    assert_cases(&*lints::unit_arg("m".to_owned()), &cases);
}

// ---- usage and gate notes ----

type Constructor = fn(String) -> Box<dyn RuleCheck>;

/// A lint that reports the nodes of a kind that the facts note.
struct NoteLint {
    name: &'static str,
    build: Constructor,
    kind: &'static str,
    code: &'static str,
    written: &'static str,
    other_kind: &'static str,
    other_written: &'static str,
    note: &'static str,
}

const fn note_lint(name: &'static str, build: Constructor, kind: &'static str, code: &'static str, written: &'static str, other: (&'static str, &'static str), note: &'static str) -> NoteLint {
    NoteLint { name, build, kind, code, written, other_kind: other.0, other_written: other.1, note }
}

/// The nodes that carry the note, and a node of another kind, with a span of its own, that must not count.
const NOTE_LINTS: [NoteLint; 10] = [
    note_lint("redundant_clone", lints::redundant_clone, "expression", "let _ = p.clone();", "p.clone()", ("identifier", "clone"), "usage:redundant-clone"),
    note_lint("collection_is_never_read", lints::collection_is_never_read, "identifier", "let p = 1;", "p", ("expression", "1"), "usage:collection-never-read"),
    note_lint("needless_type_cast", lints::needless_type_cast, "identifier", "let p = 1;", "p", ("expression", "1"), "usage:needless-type-cast"),
    note_lint("readonly_write_lock", lints::readonly_write_lock, "expression", "let _ = p.write();", "p.write()", ("identifier", "write"), "usage:readonly-write-lock"),
    note_lint("redundant_iter_cloned", lints::redundant_iter_cloned, "expression", "let _ = p.cloned();", "p.cloned()", ("identifier", "cloned"), "usage:redundant-iter-cloned"),
    note_lint("unused_trait_names", lints::unused_trait_names, "useTree", "use a::B;", "a::B", ("identifier", "B"), "usage:unused-trait-name"),
    note_lint("chunks_exact_to_as_chunks", lints::chunks_exact_to_as_chunks, "expression", "let _ = p.chunks_exact(4);", "p.chunks_exact(4)", ("identifier", "chunks_exact"), "gate:chunks-exact"),
    note_lint("inherent_to_string_shadow_display", lints::inherent_to_string_shadow_display, "inherentImpl", "impl A { }", "implA{}", ("identifier", "A"), "gate:inherent-to-string-shadow-display"),
    note_lint("boxed_local", lints::boxed_local, "identifier", "let p = 1;", "p", ("expression", "1"), "gate:boxed-local"),
    note_lint("needless_borrows_for_generic_args", lints::needless_borrows_for_generic_args, "expression", "let _ = &p;", "&p", ("'&'", "&"), "gate:needless-borrow-for-generic-arg"),
];

fn note_facts(kind: &'static str, written: &str, note: &str) -> Vec<fact_support::Spec> {
    vec![spec(kind, written, SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() })]
}

#[test]
fn a_note_lint_reports_the_nodes_of_its_kind_that_carry_its_note_and_nothing_else() {
    for lint in NOTE_LINTS {
        let (name, kind) = (lint.name, lint.kind);
        let check = (lint.build)("m".to_owned());
        let source = format!("fn f() {{\n    {}\n}}\n", lint.code);
        let hit = fact_support::run(&*check, &source, &note_facts(kind, lint.written, lint.note));
        assert_eq!(hit, [2], "{name}: the noted node is reported");
        assert!(fact_support::run(&*check, &source, &note_facts(kind, lint.written, "unrelated")).is_empty(), "{name}: another note");
        assert!(fact_support::run(&*check, &source, &[]).is_empty(), "{name}: no facts");
        let wrong = fact_support::run(&*check, &source, &note_facts(lint.other_kind, lint.other_written, lint.note));
        assert!(wrong.is_empty(), "{name}: a node of another kind");
        assert_eq!(check.needs(), FactNeed::of(&[kind], &[FactKind::Type]), "{name}: what it asks for");
        let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, &source).expect("unit");
        assert!(check.matches(&RustFrontend.parse(&unit).tree, &unit).is_empty(), "{name}: without facts");
    }
}

#[test]
fn the_message_of_a_note_lint_is_the_one_it_was_given() {
    let check = lints::redundant_clone("the message".to_owned());
    let specs = note_facts("expression", "p.clone()", "usage:redundant-clone");
    let found = matches_of(&*check, "fn f() { let _ = p.clone(); }", &specs, true);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, "the message");
}

// ---- uninhabited_references ----

fn uninhabited_note(note: &str) -> SpanFacts {
    SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

#[test]
fn a_function_returning_a_reference_to_an_uninhabited_type_and_a_dereference_of_one_are_reported() {
    let check = lints::uninhabited_references("m".to_owned());
    let returned = uninhabited_note("return:uninhabited-reference");
    let source = "fn f() -> &Void {\n    g()\n}\nfn h(a: &Void) -> u8 {\n    1\n}\nfn i() -> (&A, &B) {\n    g()\n}\nfn j() {\n    let _ = *v;\n}\n";
    let on_return = fact_support::run(&*check, source, &[spec("referenceType", "&Void", returned.clone())]);
    assert_eq!(on_return, [1], "a noted reference type of a parameter is not a return type");
    let second_only = fact_support::run(&*check, source, &[spec("referenceType", "&B", returned.clone())]);
    assert!(second_only.is_empty(), "only the first reference type of the return type is read");
    let first_of_tuple = fact_support::run(&*check, source, &[spec("referenceType", "&A", returned)]);
    assert_eq!(first_of_tuple, [7]);
    let deref = fact_support::run(&*check, source, &[spec("expression", "*v", uninhabited_note("deref:uninhabited"))]);
    assert_eq!(deref, [11]);
    let other = fact_support::run(&*check, source, &[spec("expression", "*v", uninhabited_note("other"))]);
    assert!(other.is_empty());
    let reference_note = fact_support::run(&*check, source, &[spec("expression", "*v", uninhabited_note("return:uninhabited-reference"))]);
    assert!(reference_note.is_empty());
    assert!(fact_support::run(&*check, source, &[]).is_empty());
}

#[test]
fn an_accepted_match_keeps_its_message_and_a_low_certainty_match_is_made_high() {
    let accepted = matches_of(&*refined_check(CLAMP_BOUNDS, &["expression"], false), "fn f() { let _ = v.max(0).min(9); }", &[], false);
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0].message, MESSAGE);
    let uncertain = lints::refined(Box::new(LowCertainty), CLAMP_BOUNDS, false);
    let found = matches_of(&*uncertain, "fn f() { let _ = v.max(0).min(9); }", &[], false);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].certainty, Certainty::High);
}

/// A shape check whose matches are `Low`, as an unproved shape reports them.
struct LowCertainty;

impl RuleCheck for LowCertainty {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let every = EveryNode { kinds: vec!["expression"] };
        every.matches(root, unit).into_iter().map(|found| found.with_certainty(Certainty::Low)).collect()
    }
}

// ---- zombie_processes and the facts of structs ----

/// The lines `zombie-processes` reports in one function, over a shape check of `kinds` and with `note`
/// on the expression that builds `Holder`.
fn held(kinds: &[&'static str], note: &str, body: &str) -> Vec<usize> {
    let check = lints::zombie_processes(Box::new(EveryNode { kinds: kinds.to_vec() }), "m".to_owned());
    let facts = SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() };
    let written = body.split_once("Holder(").map(|(_, rest)| format!("Holder({})", &rest[..rest.find(");").expect("call")]));
    let source = format!("fn f() {{\n{body}\n}}\n");
    fact_support::run(&*check, &source, &[spec("expression", &written.expect("a holder"), facts)])
}

#[test]
fn a_child_moved_into_a_struct_that_is_thrown_away_is_reported_however_it_is_thrown_away() {
    let spawned = "let child = Command::new(\"z\").spawn()?;";
    for thrown in ["let _h = Holder(child);", "Holder(child);", "_ = Holder(child);"] {
        assert_eq!(held(&[], lints::PLAIN_STRUCT, &format!("{spawned}\n{thrown}")), [2], "{thrown}");
        assert!(held(&[], lints::DROPPING_STRUCT, &format!("{spawned}\n{thrown}")).is_empty(), "{thrown} with a Drop");
    }
}

#[test]
fn a_tuple_struct_the_facts_know_binds_no_child_of_its_own() {
    let body = "let _h = Holder(Command::new(\"z\"));";
    for note in [lints::PLAIN_STRUCT, lints::DROPPING_STRUCT] {
        assert!(held(&["letStatement"], note, body).is_empty(), "{note}");
    }
    assert_eq!(held(&["letStatement"], "unrelated", body), [2]);
}
