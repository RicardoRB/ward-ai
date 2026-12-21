//! What the typed facts say about a place beside its type (#1276): the kind of a project type, an
//! iterator, the trait of an `impl`, the type a `let` writes and the unit type of a body.
use super::support::Probe;

#[test]
fn a_value_of_a_struct_or_an_enum_says_which_it_is() {
    let source = "struct S; enum E { A } union U { a: u8 } trait T {}\n\
        fn f(s: S, e: E, v: Vec<u8>, r: &S, n: u8, o: Option<u8>, u: U, t: &dyn T) { s; e; v; r; n; o; u; t; }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("s"), ["kind:struct"]);
    assert_eq!(probe.notes("e"), ["kind:enum"]);
    assert_eq!(probe.notes("v"), ["kind:struct"]);
    assert_eq!(probe.notes("o"), ["kind:enum"]);
    for plain in ["r", "n", "u", "t"] {
        assert!(probe.notes_with(plain, "kind:").is_empty(), "{plain}");
    }
}

#[test]
fn a_value_that_is_an_iterator_says_so() {
    let source = "struct Counter; impl Iterator for Counter { type Item = u8; fn next(&mut self) -> Option<u8> { None } } struct Plain;\n\
        fn f(c: Counter, r: &mut Counter, p: Plain, v: Vec<u8>, t: &mut dyn Iterator<Item = u8>, b: Box<dyn Iterator<Item = u8>>) { c; r; p; v; t; b; }\n\
        fn g<I: Iterator<Item = u8>>(generic: I) { generic; }\n\
        fn h(imp: impl Iterator<Item = u8>) { imp; }\n\
        fn i(n: u8, a: [u8; 2], s: &[u8], u: Missing) { n; a; s; u; }";
    let probe = Probe::new(source);
    for iterator in ["c", "r", "t", "b", "generic", "imp"] {
        assert!(probe.has(iterator, "trait:Iterator"), "{iterator}");
    }
    for other in ["p", "v", "n", "a", "s", "u"] {
        assert!(!probe.has(other, "trait:Iterator"), "{other}");
    }
}

#[test]
fn the_type_a_let_writes_is_given_at_the_type() {
    let source = "fn f() { let x: u8 = 1; let y: Vec<u16> = Vec::new(); let z = 3; x; y; z; }";
    let probe = Probe::new(source);
    let written = |wanted: &str| probe.facts(wanted).into_iter().filter_map(|found| found.ty).map(|ty| ty.name).collect::<Vec<_>>();
    assert_eq!(written("u8"), ["u8"]);
    assert_eq!(written("Vec<u16>"), ["Vec"]);
}

#[test]
fn the_trait_an_impl_names_is_given_at_its_path() {
    let source = "use std::fmt::{self, Display}; use missing::Gone;\n\
        struct S; impl Display for S { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) } }\n\
        struct T; impl Gone for T {}\n\
        struct U; impl std::ops::Drop for U { fn drop(&mut self) {} }\n\
        struct V; impl Clone for V { fn clone(&self) -> V { V } }";
    let probe = Probe::new(source);
    let named = |wanted: &str| probe.facts(wanted).into_iter().filter_map(|found| found.ty).map(|ty| ty.name).collect::<Vec<_>>();
    assert_eq!(named("Display"), ["Display"]);
    assert_eq!(named("Gone"), ["missing::Gone"]);
    assert_eq!(named("std::ops::Drop"), ["Drop"]);
    assert_eq!(named("Clone"), ["Clone"]);
}

#[test]
fn a_struct_pattern_marks_the_fields_that_are_public_and_a_non_exhaustive_struct() {
    let source = "#[non_exhaustive] pub struct Open { pub a: u8, b: u8 } pub struct Closed { pub a: u8 } pub struct Tuple(u8);\n\
        fn f(o: Open, c: Closed, t: Tuple) { let Open { a, .. } = o; let Closed { a: x } = c; let Tuple(y) = t; }";
    let probe = Probe::new(source);
    let open = probe.facts("Open{a,..}");
    assert_eq!(open[0].annotations, ["non_exhaustive"]);
    assert_eq!(open[0].ty.as_ref().map(|ty| ty.name.as_str()), Some("app::Open"));
    let closed = probe.facts("Closed{a:x}");
    assert!(closed[0].annotations.is_empty());
    assert_eq!(closed[0].members.as_ref().map(|members| members.fields.len()), Some(1));
    assert!(probe.facts("Tuple(y)").iter().all(|found| found.members.is_none()));
}

#[test]
fn a_body_whose_value_cannot_be_typed_gives_no_unit_type_in_a_const_or_a_static() {
    let source = "use rustix::pty::openpt;\n\
        const C: Option<()> = { let c_master = openpt(1)?; c_master; None };\n\
        static S: Option<()> = { let s_master = openpt(1)?; s_master; None };\n\
        fn log() {}\n\
        const OK: () = { let ok_value = log(); ok_value };";
    let probe = Probe::new(source);
    assert!(probe.facts("c_master").iter().all(|found| found.ty.is_none()));
    assert!(probe.facts("s_master").iter().all(|found| found.ty.is_none()));
}

#[test]
fn a_call_gives_the_function_it_reaches_in_a_module_a_trait_or_a_path() {
    let source = "mod a { pub fn go() {} pub struct S; impl S { pub fn make() -> u8 { 1 } } }\n\
        trait T { fn tm(); } struct U; impl T for U { fn tm() {} }\n\
        fn f() { a::go(); a::S::make(); U::tm(); <U as T>::tm(); let _ = Some(1); let _ = Missing::new(); }";
    let probe = Probe::new(source);
    let target = |wanted: &str| probe.facts(wanted).into_iter().filter_map(|found| found.call).map(|call| (call.name, call.is_static, call.declaring_type.map(|ty| ty.name))).collect::<Vec<_>>();
    assert_eq!(target("a::go()"), [("go".to_owned(), true, None)]);
    assert_eq!(target("a::S::make()"), [("make".to_owned(), true, Some("app::a::S".to_owned()))]);
    assert_eq!(target("U::tm()"), [("tm".to_owned(), true, Some("app::U".to_owned()))]);
    assert!(target("Some(1)").is_empty(), "a constructor is no function");
}

#[test]
fn a_call_of_a_name_the_analyzer_cannot_resolve_is_given_as_written_only_with_a_qualifier() {
    let source = "fn f() { frob(); other::frob(); }";
    let probe = Probe::new(source);
    assert!(probe.facts("frob()").iter().all(|found| found.call.is_none()));
    let written = probe.facts("other::frob()");
    let call = written.iter().find_map(|found| found.call.as_ref()).expect("call");
    assert_eq!((call.name.as_str(), call.annotations.as_slice()), ("frob", ["unresolved".to_owned()].as_slice()));
    assert_eq!(call.declaring_type.as_ref().map(|ty| ty.name.as_str()), Some("other"));
}
