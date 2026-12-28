//! The `unnecessary_to_owned` lint of #1281 (#1350): a copy made where the value it is made from already
//! serves, run on small sources with the facts written by hand.
mod fact_cases;
mod fact_support;

use fact_cases::{Case, assert_cases, calls, case, prim};
use fact_support::{Spec, of_type, refs, run, spec, ty, ty_of};
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef};
use ward_lang_rust::domain::fact_lints as lints;

fn check() -> Box<dyn ward_analysis_engine::domain::check::RuleCheck> {
    lints::unnecessary_to_owned("m".to_owned())
}

fn noted(note: &str) -> SpanFacts {
    SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

fn str_type() -> TypeRef {
    prim("str")
}

fn slice_of(element: TypeRef) -> TypeRef {
    ty_of("[]", vec![element])
}

fn vec_of(element: TypeRef) -> TypeRef {
    ty_of("Vec", vec![element])
}

/// A call whose parameters have the types and whose target has the notes.
fn target(parameters: Vec<TypeRef>, notes: &[&str]) -> SpanFacts {
    let annotations = notes.iter().map(|note| (*note).to_owned()).collect();
    SpanFacts { call: Some(Box::new(CallTarget { parameters, annotations, ..CallTarget::default() })), ..SpanFacts::default() }
}

/// The conversion `s{row}.{method}` of a value of the type `held` into the type `made`, as facts.
fn conversion_facts(row: usize, method: &str, made: Option<TypeRef>, held: Option<TypeRef>) -> Vec<Spec> {
    let mut facts = Vec::new();
    facts.extend(made.map(|made| spec("expression", &format!("s{row}.{method}"), of_type(made))));
    facts.extend(held.map(|held| spec("expression", &format!("s{row}"), of_type(held))));
    facts
}

/// What the case of a call is made of: the code, where `{c}` is the conversion, and the facts of the call.
struct Call<'a> {
    code: &'a str,
    method: &'a str,
    made: Option<TypeRef>,
    held: Option<TypeRef>,
    target: Option<SpanFacts>,
}

fn call_case(row: usize, call: Call, reported: bool) -> Case {
    let code = call.code.replace("{c}", &format!("s{row}.{}", call.method));
    let mut facts = conversion_facts(row, call.method, call.made, call.held);
    facts.extend(call.target.map(|known| spec("expression", &code, known)));
    case(&format!("let _ = {code};"), facts, reported)
}

fn argument(code: &'static str, method: &'static str, made: TypeRef, held: TypeRef, parameter: TypeRef, reported: bool) -> (Call<'static>, bool) {
    (Call { code, method, made: Some(made), held: Some(held), target: Some(target(vec![refs(1, parameter)], &[])) }, reported)
}

fn run_calls(rows: Vec<(Call, bool)>) {
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (call, reported))| call_case(row, call, reported)).collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn a_borrow_of_a_copy_given_where_the_borrowed_form_is_wanted_is_reported() {
    let rows = vec![
        argument("f(&{c})", "to_string()", ty("String"), str_type(), str_type(), true),
        argument("f(&{c})", "to_string()", ty("String"), ty("String"), str_type(), true),
        argument("f(&{c})", "to_owned()", ty("String"), str_type(), str_type(), true),
        argument("f(&{c})", "to_vec()", vec_of(prim("u8")), slice_of(prim("u8")), slice_of(prim("u8")), true),
        argument("f(&{c})", "to_vec()", vec_of(prim("u8")), vec_of(prim("u8")), slice_of(prim("u8")), true),
        argument("f(&{c})", "to_vec()", vec_of(prim("u8")), ty_of("[; 4]", vec![prim("u8")]), slice_of(prim("u8")), true),
        argument("f(&{c})", "to_vec()", vec_of(prim("u8")), slice_of(prim("u16")), slice_of(prim("u8")), false),
        argument("f(&{c})", "to_vec()", vec_of(prim("u8")), slice_of(prim("u8")), slice_of(prim("u16")), false),
        argument("f(&{c})", "to_path_buf()", ty("PathBuf"), ty("Path"), ty("Path"), true),
        argument("f(&{c})", "to_path_buf()", ty("PathBuf"), ty("PathBuf"), ty("Path"), true),
        argument("f(&{c})", "to_os_string()", ty("OsString"), ty("OsStr"), ty("OsStr"), true),
        argument("f(&{c})", "to_os_string()", ty("OsString"), ty("OsString"), ty("OsStr"), true),
        argument("f(&{c})", "to_string()", ty("String"), prim("i32"), str_type(), false),
        argument("f(&{c})", "to_string()", ty("String"), str_type(), ty("Path"), false),
        argument("f(&{c})", "to_lowercase()", ty("String"), str_type(), str_type(), false),
        argument("f(&{c}, 1)", "to_string()", ty("String"), str_type(), str_type(), true),
        argument("g.push(&{c})", "to_string()", ty("String"), str_type(), str_type(), true),
        argument("f({c})", "to_string()", ty("String"), str_type(), str_type(), false),
        argument("f(&({c}))", "to_string()", ty("String"), str_type(), str_type(), false),
        argument("f(*{c})", "to_string()", ty("String"), str_type(), str_type(), false),
        argument("f(-{c})", "to_string()", ty("String"), str_type(), str_type(), false),
        argument("f(!{c})", "to_string()", ty("String"), str_type(), str_type(), false),
        argument("f(&mut {c})", "to_string()", ty("String"), str_type(), str_type(), false),
        argument("f(&{c}.len())", "to_string()", ty("String"), str_type(), str_type(), false),
    ];
    run_calls(rows);
}

#[test]
fn a_conversion_with_an_argument_or_without_a_type_is_not_a_copy() {
    let parameter = || Some(target(vec![refs(1, str_type())], &[]));
    let rows = vec![
        (Call { code: "f(&{c})", method: "to_string(1)", made: Some(ty("String")), held: Some(str_type()), target: parameter() }, false),
        (Call { code: "f(&{c})", method: "to_string()", made: None, held: Some(str_type()), target: parameter() }, false),
        (Call { code: "f(&{c})", method: "to_string()", made: Some(ty("String")), held: None, target: parameter() }, false),
        (Call { code: "f(&{c})", method: "to_string()", made: Some(ty("Cow")), held: Some(str_type()), target: parameter() }, false),
        (Call { code: "f(&{c})", method: "to_string()", made: Some(ty("String")), held: Some(str_type()), target: None }, false),
    ];
    run_calls(rows);
}

#[test]
fn a_reference_parameter_is_read_only_where_its_type_is_named_in_full_and_the_call_resolved() {
    let held = |parameter: TypeRef, notes: &'static [&'static str]| (Call { code: "f(&{c})", method: "to_vec()", made: Some(vec_of(parameter.clone())), held: Some(slice_of(parameter.clone())), target: Some(target(vec![refs(1, slice_of(parameter))], notes)) }, false);
    let settled = |parameter: TypeRef, notes: &'static [&'static str]| (held(parameter, notes).0, true);
    let rows = vec![
        settled(prim("u8"), &[]),
        settled(prim("u8"), &["other"]),
        held(prim("u8"), &["unresolved"]),
        held(ty("_"), &[]),
        held(ty("dyn Foo"), &[]),
        held(ty_of("Box", vec![ty("dyn Foo")]), &[]),
        held(ty_of("Wrapper", vec![prim("u8"), ty("_")]), &[]),
        settled(ty_of("Wrapper", vec![prim("u8"), prim("u16")]), &[]),
        held(prim("u8"), &["unresolved", "other"]),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (call, reported))| call_case(row, call, reported)).collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn a_parameter_that_is_not_a_shared_reference_or_is_generic_or_is_missing_is_not_read() {
    let on = |parameters: Vec<TypeRef>, notes: &'static [&'static str], code: &'static str| {
        (Call { code, method: "to_string()", made: Some(ty("String")), held: Some(str_type()), target: Some(target(parameters, notes)) }, false)
    };
    let shared = || refs(1, str_type());
    let rows = vec![
        on(vec![ty_of("&mut", vec![str_type()])], &[], "f(&{c})"),
        on(vec![str_type()], &[], "f(&{c})"),
        on(vec![ty("&")], &[], "f(&{c})"),
        on(vec![shared()], &["generic-param:0"], "f(&{c})"),
        on(vec![shared(), shared()], &["generic-param:1"], "f(1, &{c})"),
        on(Vec::new(), &[], "f(&{c})"),
        on(vec![shared()], &[], "f(1, &{c})"),
        (on(vec![shared(), shared()], &["generic-param:0"], "f(1, &{c})").0, true),
        (on(vec![shared(), shared()], &["generic-param:2"], "f(1, &{c})").0, true),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (call, reported))| call_case(row, call, reported)).collect();
    assert_cases(&*check(), &cases);
}

/// `s{row}.{call}` declared by `declared`, given `&t{row}.{method}` as its argument.
struct Method<'a> {
    declared: Option<&'a str>,
    name: &'a str,
    notes: &'a [&'a str],
    conversion: &'a str,
    made: TypeRef,
    held: TypeRef,
}

fn method_case(row: usize, method: Method, borrowed: bool, reported: bool) -> Case {
    let argument = format!("{}t{row}.{}", if borrowed { "&" } else { "" }, method.conversion);
    let call = format!("c{row}.{}({argument})", method.name);
    let mut facts = vec![spec("expression", &format!("t{row}.{}", method.conversion), of_type(method.made)), spec("expression", &format!("t{row}"), of_type(method.held))];
    facts.extend(method.declared.map(|owner| {
        let mut known = calls(Some(owner), method.notes);
        known.ty = None;
        spec("expression", &call, known)
    }));
    case(&format!("let _ = {call};"), facts, reported)
}

fn method(declared: &'static str, name: &'static str, conversion: &'static str, made: TypeRef, held: TypeRef) -> Method<'static> {
    Method { declared: Some(declared), name, notes: &[], conversion, made, held }
}

#[test]
fn a_copy_given_to_a_pattern_or_path_parameter_of_a_method_of_str_or_path_is_reported() {
    let text = || method("str", "contains", "to_string()", ty("String"), str_type());
    let path = |name| method("Path", name, "to_path_buf()", ty("PathBuf"), ty("Path"));
    let mut cases = vec![
        method_case(0, text(), true, true),
        method_case(1, Method { name: "starts_with", ..text() }, true, true),
        method_case(2, Method { name: "ends_with", ..text() }, true, true),
        method_case(3, Method { name: "find", ..text() }, true, true),
        method_case(4, Method { name: "rfind", ..text() }, true, true),
        method_case(5, Method { name: "split", ..text() }, true, true),
        method_case(6, Method { name: "rsplit", ..text() }, true, true),
        method_case(7, Method { name: "split_once", ..text() }, true, true),
        method_case(8, Method { name: "rsplit_once", ..text() }, true, true),
        method_case(9, Method { name: "matches", ..text() }, true, true),
        method_case(10, Method { name: "replace", ..text() }, true, true),
        method_case(11, path("join"), true, true),
        method_case(12, path("starts_with"), true, true),
        method_case(13, path("ends_with"), true, true),
        method_case(14, method("Path", "join", "to_os_string()", ty("OsString"), ty("OsStr")), true, true),
    ];
    cases.extend([
        method_case(15, Method { name: "len", ..text() }, true, false),
        method_case(16, Method { declared: Some("Foo"), ..text() }, true, false),
        method_case(17, Method { name: "join", ..text() }, true, false),
        method_case(18, path("contains"), true, false),
        method_case(19, method("str", "contains", "to_vec()", vec_of(prim("u8")), slice_of(prim("u8"))), true, false),
        method_case(20, Method { notes: &["unresolved"], ..text() }, true, false),
        method_case(21, Method { declared: None, ..text() }, true, false),
        method_case(22, text(), false, false),
    ]);
    assert_cases(&*check(), &cases);
}

#[test]
fn only_the_first_argument_of_a_method_that_takes_a_pattern_is_read() {
    let source = "fn f() {\n    c.replace(\n        &a.to_string(),\n        &b.to_string(),\n    );\n}\n";
    let facts = vec![
        spec("expression", "c.replace(&a.to_string(), &b.to_string(),)", calls(Some("str"), &[])),
        spec("expression", "a.to_string()", of_type(ty("String"))),
        spec("expression", "a", of_type(str_type())),
        spec("expression", "b.to_string()", of_type(ty("String"))),
        spec("expression", "b", of_type(str_type())),
    ];
    assert_eq!(run(&*check(), source, &facts), [3]);
}

#[test]
fn a_call_that_is_no_method_call_is_not_read_as_a_method_of_str() {
    let facts = vec![spec("expression", "contains(&t.to_string())", calls(Some("str"), &[])), spec("expression", "t.to_string()", of_type(ty("String"))), spec("expression", "t", of_type(str_type()))];
    assert_cases(&*check(), &[case("let _ = contains(&t.to_string());", facts, false)]);
}

/// `let _ = s{row}.to_string().{call};` with the facts of the call and of the copy.
fn receiver_case(row: usize, call: &str, made: TypeRef, held: TypeRef, call_facts: SpanFacts, reported: bool) -> Case {
    let written = format!("s{row}.{call}");
    let conversion = written.split_once(").").map_or(written.clone(), |(before, _)| format!("{before})"));
    let facts = vec![spec("expression", &written, call_facts), spec("expression", &conversion, of_type(made)), spec("expression", &format!("s{row}"), of_type(held))];
    case(&format!("let _ = {written};"), facts, reported)
}

fn shared_call(declared: &str, notes: &[&str]) -> SpanFacts {
    let mut known = calls(Some(declared), notes);
    known.annotations = vec!["receiver:shared".to_owned()];
    known
}

#[test]
fn a_method_of_the_borrowed_form_called_on_a_copy_is_reported_where_the_receiver_is_shared() {
    let (text, bytes) = (|| ty("String"), || vec_of(prim("u8")));
    let cases = [
        receiver_case(0, "to_string().trim()", text(), str_type(), shared_call("str", &[]), true),
        receiver_case(1, "to_string().trim()", text(), str_type(), shared_call("String", &[]), false),
        receiver_case(2, "to_string().trim()", text(), str_type(), calls(Some("str"), &[]), false),
        receiver_case(3, "to_string().trim()", text(), str_type(), shared_call("str", &["unresolved"]), false),
        receiver_case(4, "to_string().trim()", text(), str_type(), shared_call("str", &["trait-fn:Display"]), false),
        receiver_case(5, "to_string().trim()", text(), str_type(), shared_call("str", &["other"]), true),
        receiver_case(6, "to_vec().len()", bytes(), slice_of(prim("u8")), shared_call("[]", &[]), true),
        receiver_case(7, "to_vec().len()", bytes(), slice_of(prim("u8")), shared_call("str", &[]), false),
        receiver_case(8, "to_path_buf().file_name()", ty("PathBuf"), ty("Path"), shared_call("Path", &[]), true),
        receiver_case(9, "to_string().trim()", text(), prim("i32"), shared_call("str", &[]), false),
        receiver_case(10, "to_string().trim()", text(), str_type(), SpanFacts::default(), false),
    ];
    assert_cases(&*check(), &cases);
}

#[test]
fn a_copy_is_left_alone_where_its_name_is_written_again_or_is_not_a_plain_name() {
    let specs = |names: &[&str]| -> Vec<Spec> {
        names
            .iter()
            .flat_map(|name| [spec("expression", &format!("{name}.to_string().trim()"), shared_call("str", &[])), spec("expression", &format!("{name}.to_string()"), of_type(ty("String"))), spec("expression", name, of_type(str_type()))])
            .collect()
    };
    let cases = [
        case("let _ = a.to_string().trim();", specs(&["a"]), true),
        case("let _ = (b.to_string().trim(), b);", specs(&["b"]), false),
        case("let _ = self.c.to_string().trim();", specs(&["self.c"]), false),
        case("let _ = d().to_string().trim();", specs(&["d()"]), false),
        case("let _ = r#type.to_string().trim();", specs(&["r#type"]), false),
        case("let _ = (e_1.to_string().trim(), 1);", specs(&["e_1"]), true),
    ];
    assert_cases(&*check(), &cases);
}

#[test]
fn the_copy_at_the_end_of_a_block_is_reported_where_its_name_is_written_once_in_the_block() {
    let source = "fn a() -> usize {\n    s1.to_string().len()\n}\nfn b() -> usize {\n    let _ = s2;\n    s2.to_string().len()\n}\nfn c() -> usize {\n    s3.to_string().len() + s3.len()\n}\nfn d() -> usize {\n    s4.to_string().trim().len()\n}\nfn e() -> usize {\n    let _ = s5.len();\n    1\n}\n";
    let specs: Vec<Spec> = [1, 2, 3, 4]
        .into_iter()
        .flat_map(|row| {
            let tail = if row == 4 { format!("s{row}.to_string().trim()") } else { format!("s{row}.to_string().len()") };
            [spec("expression", &tail, shared_call("str", &[])), spec("expression", &format!("s{row}.to_string()"), of_type(ty("String"))), spec("expression", &format!("s{row}"), of_type(str_type()))]
        })
        .collect();
    assert_eq!(run(&*check(), source, &specs), [2, 12]);
}

fn conversion_facts_of(name: &str) -> Vec<Spec> {
    vec![spec("expression", &format!("{name}.to_vec()"), of_type(vec_of(prim("u8")))), spec("expression", name, of_type(slice_of(prim("u8"))))]
}

#[test]
fn a_for_loop_over_a_copy_of_what_it_could_borrow_is_reported_where_the_name_is_written_once() {
    let vector = |row: usize| conversion_facts(row, "to_vec()", Some(vec_of(prim("u8"))), Some(slice_of(prim("u8"))));
    let text = |row: usize| conversion_facts(row, "to_string()", Some(ty("String")), Some(str_type()));
    let cases = [
        case("for _ in &s0.to_vec() {}", vector(0), true),
        case("for _ in s1.to_vec() {}", vector(1), true),
        case("for _ in &s2.to_string() {}", text(2), true),
        case("for _ in s3.to_string() {}", text(3), false),
        case("for _ in &s4.to_vec() { s4.push(1); }", vector(4), false),
        case("for _ in &self.s5.to_vec() {}", conversion_facts_of("self.s5"), false),
        case("for _ in s6 {}", Vec::new(), false),
        case("for _ in s7.to_vec().iter() {}", vector(7), false),
    ];
    assert_cases(&*check(), &cases);
}

#[test]
fn a_gate_note_reports_an_argument_that_needs_no_conversion_for_a_generic_parameter() {
    let facts = |note: &str| vec![spec("expression", "f(&s.to_string())", noted(note))];
    let hit = [case("let _ = f(&s.to_string());", facts("gate:unnecessary-to-owned-for-generic-arg"), true)];
    let miss = [case("let _ = f(&s.to_string());", facts("gate:other"), false)];
    assert_cases(&*check(), &hit);
    assert_cases(&*check(), &miss);
}
