//! The `Debug` formatting lint of #1281 (#1350): which placeholders of a format string format a path with
//! `{:?}`, run on small sources with the facts written by hand.
mod fact_cases;
mod fact_support;

use fact_cases::{Case, assert_cases, calls, case, prim};
use fact_support::{of_type, refs, run, spec, ty, ty_of};
use ward_analysis_api::domain::types::{SpanFacts, TypeRef};
use ward_lang_rust::domain::fact_lints as lints;

fn noted(note: &str) -> SpanFacts {
    SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

fn path_buf() -> TypeRef {
    ty("PathBuf")
}

/// A statement where `{p}`, `{q}` and `{t}` are the names of a path, a second path and a string.
fn formatting(row: usize, code: &str, reported: bool) -> Case {
    let name = |letter: &str| format!("{letter}{row}");
    let code = code.replace("{p}", &name("p")).replace("{q}", &name("q")).replace("{t}", &name("t"));
    let facts = vec![spec("expression", &name("p"), of_type(path_buf())), spec("expression", &name("q"), of_type(ty("Path"))), spec("expression", &name("t"), of_type(ty("String")))];
    let present: Vec<_> = facts.into_iter().filter(|(_, written, _)| code.contains(written.as_str())).collect();
    case(&code, present, reported)
}

fn check() -> Box<dyn ward_analysis_engine::domain::check::RuleCheck> {
    lints::unnecessary_debug_formatting("m".to_owned())
}

#[test]
fn a_debug_placeholder_of_a_path_is_reported_and_a_display_one_is_not() {
    let rows = [
        (r#"println!("{:?}", {p});"#, true),
        (r#"println!("{}", {p});"#, false),
        (r#"println!("{:#?}", {p});"#, true),
        (r#"println!("{:>10?}", {p});"#, true),
        (r#"println!("{:x}", {p});"#, false),
        (r#"println!("{:5}", {p});"#, false),
        (r#"println!("{:?}", {t});"#, false),
        (r#"println!("{{:?}}", {p});"#, false),
        (r#"println!("x{{ {:?}", {p});"#, true),
        (r#"println!("x}} {:?}", {p});"#, true),
        (r#"println!("{{}} {:?}", {p});"#, true),
        (r#"println!("} {:?}", {p});"#, true),
        (r#"println!("{", {p});"#, false),
        (r#"println!("{:?", {p});"#, false),
        (r#"println!(r"{:?}", {p});"#, false),
        ("println!({t}, {p});", false),
        ("println!();", false),
        (r#"println!("{:?}");"#, false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, reported))| formatting(row, code, reported)).collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn the_placeholders_are_numbered_by_position_unless_they_say_which_argument() {
    let rows = [
        (r#"println!("{:?} {}", {p}, {t});"#, true),
        (r#"println!("{} {:?}", {t}, {p});"#, true),
        (r#"println!("{} {:?}", {p}, {t});"#, false),
        (r#"println!("{:?} {}", {t}, {p});"#, false),
        (r#"println!("{} {} {:?}", {t}, {t}, {p});"#, true),
        (r#"println!("{0:?} {0}", {p});"#, true),
        (r#"println!("{0 :?}", {p});"#, true),
        (r#"println!("{1:?}", {t}, {p});"#, true),
        (r#"println!("{1:?}", {p}, {t});"#, false),
        (r#"println!("{1} {0:?}", {p}, {t});"#, true),
        (r#"println!("{1} {0:?}", {t}, {p});"#, false),
        (r#"println!("{:?} {0}", {p});"#, true),
        (r#"println!("{5:?}", {p});"#, false),
        (r#"println!("{name:?}", name = {p});"#, true),
        (r#"println!("{name:?}", name = {t});"#, false),
        (r#"println!("{name}", name = {p});"#, false),
        (r#"println!("{:?}", {p}, name = {t});"#, true),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, reported))| formatting(row, code, reported)).collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn a_width_or_a_precision_taken_from_an_argument_moves_the_numbering_so_nothing_is_reported() {
    let rows = [(r#"println!("{:>1$?}", {p}, 8);"#, false), (r#"println!("{:.*?}", 2, {p});"#, false), (r#"println!("{:>width$?}", {p}, width = 8);"#, false), (r#"println!("{:>5?}", {p});"#, true)];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, reported))| formatting(row, code, reported)).collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn every_kind_of_path_is_reported_and_so_is_one_behind_references() {
    let held = [
        (ty("Path"), true),
        (path_buf(), true),
        (ty("OsStr"), true),
        (ty("OsString"), true),
        (refs(1, path_buf()), true),
        (refs(2, ty("Path")), true),
        (ty_of("&mut", vec![ty("OsStr")]), true),
        (ty("String"), false),
        (ty("str"), false),
        (prim("u8"), false),
        (ty("PathBufs"), false),
        (ty_of("Option", vec![path_buf()]), false),
    ];
    let cases: Vec<Case> = held
        .into_iter()
        .enumerate()
        .map(|(row, (held, reported))| {
            let name = format!("p{row}");
            case(&format!("println!(\"{{:?}}\", {name});"), vec![spec("expression", &name, of_type(held))], reported)
        })
        .collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn an_argument_without_a_type_is_not_reported() {
    assert_cases(&*check(), &[case(r#"println!("{:?}", p);"#, Vec::new(), false)]);
}

#[test]
fn the_macros_that_format_are_read_with_the_arguments_that_come_before_the_format_string() {
    let rows = [
        (r#"let _ = format!("{:?}", {p});"#, true),
        (r#"print!("{:?}", {p});"#, true),
        (r#"eprint!("{:?}", {p});"#, true),
        (r#"eprintln!("{:?}", {p});"#, true),
        (r#"panic!("{:?}", {p});"#, true),
        (r#"unreachable!("{:?}", {p});"#, true),
        (r#"todo!("{:?}", {p});"#, true),
        (r#"unimplemented!("{:?}", {p});"#, true),
        (r#"write!(f, "{:?}", {p});"#, true),
        (r#"writeln!(f, "{:?}", {p});"#, true),
        (r#"write!(f, "{:?}", {t});"#, false),
        (r#"write!("{:?}", {p});"#, false),
        (r#"let _ = dbg!("{:?}", {p});"#, false),
        (r#"assert!(ok, "{:?}", {p});"#, false),
        (r#"let _ = vec!["{:?}", {p}];"#, false),
        (r#"let _ = std::format!("{:?}", {p});"#, false),
        (r#"let _ = println!("{:?}", {p});"#, true),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, reported))| formatting(row, code, reported)).collect();
    assert_cases(&*check(), &cases);
}

/// A statement that formats the captured name `NAME` (the name of the row), with the notes on the macro call spelled `written`.
fn captured(row: usize, code: &str, kind: &'static str, written: &str, notes: &[&str], reported: bool) -> Case {
    let name = format!("path{row}");
    let named = |text: &str| text.replace("NAME", &name);
    let specs = notes.iter().map(|note| spec(kind, &named(written), noted(&named(note)))).collect();
    case(&named(code), specs, reported)
}

#[test]
fn a_captured_name_that_the_facts_note_as_a_path_is_reported_at_the_format_string() {
    let semi = "macroInvocationSemi";
    let (note, other_note) = ("captured-path:NAME", "captured-path:other");
    let rows: [(&str, &'static str, &str, &[&str], bool); 10] = [
        (r#"println!("{NAME:?}");"#, semi, r#"println!("{NAME:?}");"#, &[note], true),
        (r#"println!("{other:?}");"#, semi, r#"println!("{other:?}");"#, &[note], false),
        (r#"println!("{NAME}");"#, semi, r#"println!("{NAME}");"#, &[note], false),
        (r#"println!("{NAME:?}");"#, semi, r#"println!("{NAME:?}");"#, &[], false),
        (r#"println!("{NAME:?}");"#, semi, r#"println!("{NAME:?}");"#, &["captured-path"], false),
        (r#"println!("{NAME:?}", NAME = other);"#, semi, r#"println!("{NAME:?}", NAME = other);"#, &[note], false),
        (r#"let _ = format!("{NAME:?}");"#, "macroInvocation", r#"format!("{NAME:?}")"#, &[note], true),
        (r#"let _ = format!("{NAME:?} {}", t);"#, "macroInvocation", r#"format!("{NAME:?} {}", t)"#, &[note], true),
        (r#"println!("{NAME:?} {other:?}");"#, semi, r#"println!("{NAME:?} {other:?}");"#, &[other_note], true),
        (r#"println!("{NAME:?}");"#, semi, r#"println!("{NAME:?}");"#, &[other_note], false),
    ];
    let cases: Vec<Case> = rows.into_iter().enumerate().map(|(row, (code, kind, written, notes, reported))| captured(row, code, kind, written, notes, reported)).collect();
    assert_cases(&*check(), &cases);
}

#[test]
fn a_path_formatted_inside_an_implementation_of_debug_is_left_alone() {
    let source = "impl fmt::Debug for A {\n    fn fmt(&self) {\n        println!(\"{:?}\", p1);\n    }\n}\nimpl Debug for B {\n    fn fmt(&self) {\n        println!(\"{:?}\", p2);\n    }\n}\nimpl std::fmt::Debug for C {\n    fn fmt(&self) {\n        println!(\"{:?}\", p3);\n    }\n}\nimpl Display for D {\n    fn fmt(&self) {\n        println!(\"{:?}\", p4);\n    }\n}\nimpl MyDebug for E {\n    fn fmt(&self) {\n        println!(\"{:?}\", p5);\n    }\n}\nimpl F {\n    fn fmt(&self) {\n        println!(\"{:?}\", p6);\n    }\n}\nimpl Debug for G {\n    fn fmt(&self) {\n        fn inner() {\n            println!(\"{:?}\", p7);\n        }\n    }\n}\nfn after() {\n    println!(\"{:?}\", p8);\n}\nimpl Debug for H {\n}\n";
    let specs: Vec<_> = (1..=8).map(|row| spec("expression", &format!("p{row}"), of_type(path_buf()))).collect();
    let lines = run(&*check(), source, &specs);
    assert_eq!(lines, [18, 23, 28, 39]);
}

#[test]
fn a_path_given_by_a_call_is_reported_by_its_type_whatever_the_call_is() {
    let mut returned = calls(Some("Foo"), &["unresolved"]);
    returned.ty = Some(path_buf());
    let cases = [case(r#"println!("{:?}", foo.path());"#, vec![spec("expression", "foo.path()", returned)], true)];
    assert_cases(&*check(), &cases);
}
