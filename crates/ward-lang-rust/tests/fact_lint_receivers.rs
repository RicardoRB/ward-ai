//! The expression lints of #1281 that read a call's receiver and the type of the call (#1350), run on small
//! sources with the facts written by hand: `Mutex::lock`, `NonZero::get`, `as_deref`, `as_ref`, `to_owned`,
//! `type_id` and `sort`.
mod fact_cases;
mod fact_support;

use fact_cases::{Case, assert_cases, calls, case, prim};
use fact_support::{of_type, refs, spec, ty, ty_of};
use ward_analysis_api::domain::types::{SpanFacts, TypeRef};
use ward_lang_rust::domain::fact_lints as lints;

fn noted(note: &str) -> SpanFacts {
    SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

fn mutable(inner: TypeRef) -> TypeRef {
    ty_of("&mut", vec![inner])
}

fn mutex() -> TypeRef {
    ty_of("Mutex", vec![prim("u8")])
}

/// `r{row}.{call}` whose receiver has the type, and whose call is declared by the type given.
fn on_receiver(row: usize, call: &str, receiver: Option<TypeRef>, declared: Option<&str>, reported: bool) -> Case {
    let mut facts = Vec::new();
    facts.extend(receiver.map(|held| spec("expression", &format!("r{row}"), of_type(held))));
    facts.extend(declared.map(|owner| spec("expression", &format!("r{row}.{call}"), calls(Some(owner), &[]))));
    case(&format!("let _ = r{row}.{call};"), facts, reported)
}

#[test]
fn lock_on_a_mutable_reference_to_a_mutex_is_reported_through_boxes_and_references() {
    let boxed = |inner| ty_of("Box", vec![inner]);
    let rows = [
        ("lock()", Some(mutable(mutex())), Some("Mutex"), true),
        ("lock()", Some(mutable(mutable(mutex()))), Some("Mutex"), true),
        ("lock()", Some(mutable(boxed(mutex()))), Some("Mutex"), true),
        ("lock()", Some(mutable(boxed(boxed(mutex())))), Some("Mutex"), true),
        ("lock()", Some(boxed(mutex())), Some("Mutex"), false),
        ("lock()", Some(mutex()), Some("Mutex"), false),
        ("lock()", Some(refs(1, mutex())), Some("Mutex"), false),
        ("lock()", Some(mutable(ty("RwLock"))), Some("Mutex"), false),
        ("lock()", Some(mutable(boxed(ty("RwLock")))), Some("Mutex"), false),
        ("lock()", Some(mutable(mutex())), Some("RwLock"), false),
        ("lock()", Some(mutable(mutex())), None, false),
        ("lock()", None, Some("Mutex"), false),
        ("try_lock()", Some(mutable(mutex())), Some("Mutex"), false),
        ("lock(1)", Some(mutable(mutex())), Some("Mutex"), false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (call, receiver, declared, reported))| on_receiver(row, call, receiver, declared, reported)).collect();
    assert_cases(&*lints::mut_mutex_lock("m".to_owned()), &cases);
}

fn non_zero(inner: TypeRef) -> TypeRef {
    ty_of("NonZero", vec![inner])
}

/// `nz{row}.get()` of a `NonZero` of the type, and the code made of that call.
fn non_zero_case(row: usize, code: &str, held: Option<TypeRef>, declared: &str, reported: bool) -> Case {
    let get = format!("nz{row}.get()");
    let mut facts = vec![spec("expression", &get, calls(Some(declared), &[]))];
    facts.extend(held.map(|held| spec("expression", &format!("nz{row}"), of_type(held))));
    case(&format!("let _ = {};", code.replace("{get}", &get)), facts, reported)
}

#[test]
fn a_method_that_non_zero_has_itself_is_reported_after_get_only_where_the_integer_type_has_it() {
    let rows = [
        ("{get}.leading_zeros()", Some(non_zero(prim("u32"))), "NonZero", true),
        ("{get}.trailing_zeros()", Some(non_zero(prim("i32"))), "NonZero", true),
        ("{get}.is_power_of_two()", Some(non_zero(prim("u32"))), "NonZero", true),
        ("{get}.is_power_of_two()", Some(non_zero(prim("usize"))), "NonZero", true),
        ("{get}.is_power_of_two()", Some(non_zero(prim("i32"))), "NonZero", false),
        ("{get}.ilog2()", Some(non_zero(prim("u8"))), "NonZero", true),
        ("{get}.ilog2()", Some(non_zero(prim("i8"))), "NonZero", false),
        ("{get}.ilog10()", Some(non_zero(prim("u64"))), "NonZero", true),
        ("{get}.ilog10()", Some(non_zero(prim("i64"))), "NonZero", false),
        ("{get}.count_ones()", Some(non_zero(prim("u32"))), "NonZero", false),
        ("{get}.leading_zeros(1)", Some(non_zero(prim("u32"))), "NonZero", false),
        ("{get}.leading_zeros()", Some(refs(2, non_zero(prim("u32")))), "NonZero", true),
        ("{get}.leading_zeros()", Some(non_zero(ty("Foo"))), "NonZero", false),
        ("{get}.leading_zeros()", Some(ty_of("Wrapping", vec![prim("u32")])), "NonZero", false),
        ("{get}.leading_zeros()", Some(non_zero(prim("u32"))), "Other", false),
        ("{get}.leading_zeros()", None, "NonZero", false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, held, declared, reported))| non_zero_case(row, code, held, declared, reported)).collect();
    assert_cases(&*lints::needless_nonzero_get("m".to_owned()), &cases);
}

#[test]
fn a_get_with_arguments_or_another_name_is_not_the_get_of_a_non_zero() {
    let cases = [
        case("let _ = nz0.get(1).leading_zeros();", vec![spec("expression", "nz0.get(1)", calls(Some("NonZero"), &[])), spec("expression", "nz0", of_type(non_zero(prim("u32"))))], false),
        case("let _ = nz1.value().leading_zeros();", vec![spec("expression", "nz1.value()", calls(Some("NonZero"), &[])), spec("expression", "nz1", of_type(non_zero(prim("u32"))))], false),
    ];
    assert_cases(&*lints::needless_nonzero_get("m".to_owned()), &cases);
}

#[test]
fn a_division_by_get_of_a_non_zero_is_reported_for_an_unsigned_integer_of_the_same_type() {
    let rows = [
        ("a{row} / {get}", "u32", "u32", true),
        ("a{row} % {get}", "u32", "u32", true),
        ("a{row} / ({get})", "u32", "u32", true),
        ("a{row} * {get}", "u32", "u32", false),
        ("a{row} + {get}", "u32", "u32", false),
        ("a{row} / {get}", "i32", "i32", false),
        ("a{row} % {get}", "i32", "i32", false),
        ("a{row} / {get}", "u64", "u32", false),
    ];
    let cases: Vec<Case> = rows
        .into_iter()
        .enumerate()
        .map(|(row, (code, left, held, reported))| {
            let get = format!("nz{row}.get()");
            let facts = vec![spec("expression", &get, calls(Some("NonZero"), &[])), spec("expression", &format!("nz{row}"), of_type(non_zero(prim(held)))), spec("expression", &format!("a{row}"), of_type(prim(left)))];
            case(&format!("let _ = {};", code.replace("{row}", &row.to_string()).replace("{get}", &get)), facts, reported)
        })
        .collect();
    assert_cases(&*lints::needless_nonzero_get("m".to_owned()), &cases);
}

#[test]
fn a_division_whose_left_operand_has_no_type_is_not_reported() {
    let facts = vec![spec("expression", "nz.get()", calls(Some("NonZero"), &[])), spec("expression", "nz", of_type(non_zero(prim("u32"))))];
    assert_cases(&*lints::needless_nonzero_get("m".to_owned()), &[case("let _ = a / nz.get();", facts, false)]);
}

#[test]
fn a_non_zero_get_in_a_constant_context_is_left_out_and_one_outside_is_reported() {
    let facts = |names: &[&str]| -> Vec<fact_support::Spec> {
        names.iter().flat_map(|nz| [spec("expression", &format!("{nz}.get()"), calls(Some("NonZero"), &[])), spec("expression", nz, of_type(non_zero(prim("u32"))))]).collect()
    };
    let source = "const C: u32 = a.get().ilog2();\nstatic S: u32 = b.get().ilog2();\nconst fn g() -> u32 {\n    { c.get().ilog2() }\n}\nconst unsafe fn h() -> u32 {\n    d.get().ilog2()\n}\nunsafe fn i() -> u32 {\n    e.get().ilog2()\n}\nfn j() -> u32 {\n    k.get().ilog2()\n}\nfn l() -> u32 {\n    let n = const { 1 };\n    m.get().ilog2()\n}\n";
    let lines = fact_support::run(&*lints::needless_nonzero_get("m".to_owned()), source, &facts(&["a", "b", "c", "d", "e", "k", "m"]));
    assert_eq!(lines, [10, 13, 17]);
}

fn option(inner: &str) -> TypeRef {
    ty_of("Option", vec![ty(inner)])
}

/// `o{row}.{method}` with the type of the receiver and of the call, the call declared by `declared`.
fn deref_case(row: usize, method: &str, before: Option<TypeRef>, after: Option<TypeRef>, declared: Option<&str>, reported: bool) -> Case {
    let call = format!("o{row}.{method}");
    let mut known = declared.map_or_else(SpanFacts::default, |owner| calls(Some(owner), &[]));
    known.ty = after;
    let mut facts = vec![spec("expression", &call, known)];
    facts.extend(before.map(|held| spec("expression", &format!("o{row}"), of_type(held))));
    case(&format!("let _ = {call};"), facts, reported)
}

#[test]
fn as_deref_on_an_option_that_gives_the_same_type_back_is_reported() {
    let option_of = |name| Some(option(name));
    let cases = [
        deref_case(0, "as_deref()", option_of("A"), option_of("A"), Some("Option"), true),
        deref_case(1, "as_deref_mut()", option_of("A"), option_of("A"), Some("Option"), false),
        deref_case(2, "as_deref()", option_of("A"), option_of("B"), Some("Option"), false),
        deref_case(3, "as_deref()", None, None, Some("Option"), false),
        deref_case(4, "as_deref()", Some(ty("Result")), Some(ty("Result")), Some("Option"), false),
        deref_case(5, "as_deref()", option_of("A"), option_of("A"), Some("Result"), false),
        deref_case(6, "as_deref()", option_of("A"), option_of("A"), None, false),
        deref_case(7, "as_deref(1)", option_of("A"), option_of("A"), Some("Option"), false),
        deref_case(8, "as_ref()", option_of("A"), option_of("A"), Some("Option"), false),
        deref_case(9, "as_deref()", option_of("A"), None, Some("Option"), false),
    ];
    assert_cases(&*lints::needless_option_as_deref("m".to_owned()), &cases);
}

#[test]
fn as_deref_mut_on_a_field_is_reported_but_on_a_plain_name_it_is_a_reborrow_and_is_not() {
    let mut known = calls(Some("Option"), &[]);
    known.ty = Some(option("A"));
    let facts = |receiver: &str, call: &str| vec![spec("expression", receiver, of_type(option("A"))), spec("expression", call, known.clone())];
    let cases = [
        case("let _ = self.o.as_deref_mut();", facts("self.o", "self.o.as_deref_mut()"), true),
        case("let _ = o.as_deref_mut();", facts("o", "o.as_deref_mut()"), false),
        case("let _ = p.as_deref();", facts("p", "p.as_deref()"), true),
    ];
    assert_cases(&*lints::needless_option_as_deref("m".to_owned()), &cases);
}

type Constructor = fn(String) -> Box<dyn ward_analysis_engine::domain::check::RuleCheck>;

/// The lints that report the nodes of a kind that the facts note: the statement, the node and the note that makes it a hit.
const NOTED_LINTS: [(&str, &str, &str, &str, &str); 6] = [
    ("zst_offset", "expression", "let _ = p.add(1);", "p.add(1)", "zst-pointee"),
    ("unnecessary_fallible_conversions", "expression", "let _ = p.try_into();", "p.try_into()", "infallible-conversion"),
    ("ref_binding_to_reference", "identifierPattern", "let ref p = q;", "ref p", "ref-binding-to-reference"),
    ("result_large_err", "type_", "let _: Result<u8, E> = q;", "Result<u8, E>", "large-error:128"),
    ("renamed_function_params", "identifierPattern", "let p = q;", "p", "renamed-param:x"),
    ("needless_borrow", "expression", "let _ = &p;", "&p", "borrow:needless"),
];

fn noted_lint(name: &str) -> Constructor {
    match name {
        "zst_offset" => lints::zst_offset,
        "unnecessary_fallible_conversions" => lints::unnecessary_fallible_conversions,
        "ref_binding_to_reference" => lints::ref_binding_to_reference,
        "result_large_err" => lints::result_large_err,
        "renamed_function_params" => lints::renamed_function_params,
        "needless_borrow" => lints::needless_borrow,
        other => panic!("{other} is no lint of notes"),
    }
}

#[test]
fn a_lint_of_a_note_reports_the_node_that_carries_it_and_no_other_note() {
    for (name, kind, code, written, note) in NOTED_LINTS {
        let check = noted_lint(name)("m".to_owned());
        let cases = [case(code, vec![spec(kind, written, noted(note))], true), case(code, vec![spec(kind, written, noted("unrelated-note"))], false), case(code, Vec::new(), false)];
        let found: Vec<bool> = cases.iter().map(|each| fact_cases::reported(&*check, std::slice::from_ref(each))[0]).collect();
        assert_eq!(found, [true, false, false], "{name}");
    }
}

#[test]
fn a_prefix_note_of_a_lint_needs_its_colon() {
    let check = lints::result_large_err("m".to_owned());
    let code = "let _: Result<u8, E> = q;";
    let cases = [case(code, vec![spec("type_", "Result<u8, E>", noted("large-error"))], false)];
    assert_cases(&*check, &cases);
}
