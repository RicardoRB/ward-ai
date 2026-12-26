//! The notes the compiler's facts give for items and patterns (#1280): the `_` pattern, the sizes
//! of the variants of an enum, the size of a `Copy` parameter, and the provided methods an `impl`
//! leaves out, read from rust-analyzer.
use super::support::Probe;

#[test]
fn a_wildcard_that_ignores_a_unit_value_has_the_unit_type() {
    let source = "fn f() { let _: () = (); let _ = (); match () { _ => {} } let g = |_: ()| 1; g(()); let _: u8 = 1; }";
    let probe = Probe::new(source);
    let units = probe.facts("_").into_iter().filter(|found| found.ty.as_ref().is_some_and(|ty| ty.name == "()")).count();
    assert_eq!(units, 3, "the typed let, the arm and the closure parameter; not the let with no type");
}

#[test]
fn a_wildcard_parameter_of_a_function_ignores_nothing() {
    let source = "fn f(_: ()) {} trait T { fn g(_: ()); }";
    let probe = Probe::new(source);
    assert!(probe.facts("_").iter().all(|found| found.ty.is_none()));
}

/// The `single_variant` notes of the last `_` of each case, a function of `params` and `body`, in a
/// crate that holds `declarations`.
fn singles(declarations: &str, cases: &[(&str, &str)]) -> Vec<Vec<String>> {
    let functions: String = cases.iter().enumerate().map(|(index, (params, body))| format!("fn case{index}({params}) {{ {body} }}\n")).collect();
    let probe = Probe::new(&format!("{declarations}\n{functions}"));
    let wildcards: Vec<Vec<String>> = probe.facts("_").into_iter().map(|found| found.annotations.into_iter().filter(|note| note.starts_with("single_variant:")).collect()).collect();
    let mut seen = 0;
    cases
        .iter()
        .map(|(_, body)| {
            seen += body.matches('_').count();
            wildcards[seen - 1].clone()
        })
        .collect()
}

fn left(name: &str) -> Vec<String> {
    vec![format!("single_variant:{name}")]
}

#[test]
fn the_last_arm_of_a_match_stands_for_the_one_variant_left() {
    let found = singles(
        "enum E { A, B, C }",
        &[
            ("e: E", "match e { E::A | E::B => 1, _ => 2 };"),
            ("e: &E", "match e { E::A => 1, E::B => 2, _ => 3 };"),
            ("e: &&E", "match e { E::A => 1, (E::B) => 2, _ => 3 };"),
            ("e: &E", "match e { &E::A | &E::C => 1, _ => 2 };"),
        ],
    );
    assert_eq!(found, [left("C"), left("C"), left("C"), left("B")]);
}

#[test]
fn a_match_with_more_than_one_variant_left_or_no_other_arm_names_no_variant() {
    let found = singles(
        "enum E { A, B, C }",
        &[
            ("e: E", "match e { E::A => 1, _ => 2 };"),
            ("e: E", "match e { _ => 2 };"),
            ("e: E", "match e { _ => 1, E::A => 2 };"),
            ("e: E, c: bool", "match e { E::A if c => 1, E::B => 2, _ => 3 };"),
            ("e: E", "match e { E::A | E::B | E::C => 1, _ => 2 };"),
            ("o: Option<u8>", "match o { Some(_) => 1, _ => 2 };"),
            ("o: Result<u8, u8>", "match o { Ok(_) => 1, _ => 2 };"),
            ("e: E", "match e { E::A | E::Missing => 1, _ => 2 };"),
            ("n: u8", "match n { 1 => 1, _ => 2 };"),
        ],
    );
    assert!(found.iter().all(Vec::is_empty), "{found:?}");
}

#[test]
fn only_a_variant_matched_whole_counts_as_covered() {
    let arms = ["E::B(_)", "E::B(..)", "E::B(n)", "E::B(n @ 1..)", "E::B(1)", "E::B(K)", "E::C { x, y }", "E::C { .. }", "E::C { x: _, y }", "E::C { x: 1, y }"];
    let cases: Vec<(String, String)> = arms.iter().map(|arm| ("e: E".to_owned(), format!("match e {{ E::A => 1, {arm} => 2, _ => 3 }};"))).collect();
    let borrowed: Vec<(&str, &str)> = cases.iter().map(|(params, body)| (params.as_str(), body.as_str())).collect();
    let found = singles("enum E { A, B(u8), C { x: u8, y: u8 } } const K: u8 = 1;", &borrowed);
    let none = Vec::<String>::new();
    let expected = [left("C"), left("C"), left("C"), none.clone(), none.clone(), none.clone(), left("B"), left("B"), left("B"), none];
    assert_eq!(found, expected);
}

#[test]
fn an_enum_marked_non_exhaustive_is_open_only_to_other_crates() {
    let found = singles("#[non_exhaustive] enum E { A, B }", &[("e: E", "match e { E::A => 1, _ => 2 };")]);
    assert_eq!(found, [left("B")], "the crate that declares it knows every variant");
}

#[test]
fn an_enum_gives_the_sizes_of_its_two_largest_variants() {
    let source = "enum Mixed { A(u64), B(u8), C(u16), D }\nenum Alone { A(u64) }\nenum Empty { A, B }\npub(crate) enum Shown { A([u8; 12]), B(u32) }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("enumMixed{A(u64),B(u8),C(u16),D}"), ["enum_variant_sizes:16:4".to_owned()]);
    assert_eq!(probe.notes("enumEmpty{A,B}"), ["enum_variant_sizes:1:1".to_owned()]);
    assert!(probe.notes("enumAlone{A(u64)}").is_empty(), "one variant has no second size");
    assert_eq!(probe.notes("enumShown{A([u8;12]),B(u32)}"), ["enum_variant_sizes:13:8".to_owned()]);
}

#[test]
fn an_enum_with_a_variant_of_an_unknown_size_gives_no_sizes() {
    let source = "enum Open { A(Missing), B(u8), C(u8) }";
    let probe = Probe::new(source);
    assert!(probe.notes("enumOpen{A(Missing),B(u8),C(u8)}").is_empty());
}

#[test]
fn a_private_function_gives_the_size_of_the_copy_values_it_takes() {
    let source = "#[derive(Clone, Copy)] struct Pair { a: u32, b: u32 } struct Owned { a: u32 } #[derive(Clone, Copy)] struct Big([u8; 40]);\n\
        fn take(n: u8, p: Pair, r: &Pair, o: Owned, b: Big) {}\n\
        fn open(m: Missing) {}";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("p:Pair"), ["by_value_size:8".to_owned()]);
    assert_eq!(probe.notes("b:Big"), ["by_value_size:40".to_owned()]);
    for silent in ["n:u8", "r:&Pair", "o:Owned", "m:Missing"] {
        assert!(probe.notes(silent).is_empty(), "{silent}");
    }
}

#[test]
fn a_function_other_crates_may_call_gives_no_size_unless_nothing_leads_to_it() {
    let source = "#[derive(Clone, Copy)] struct Pair { a: u32, b: u32 }\n\
        pub fn exposed(p1: Pair) {}\n\
        mod hidden { pub fn inner(p2: super::Pair) {} }\n\
        pub(crate) fn limited(p3: Pair) {}\n\
        pub(super) fn narrow(p4: Pair) {}\n\
        #[no_mangle] fn fixed(p5: Pair) {}\n\
        #[export_name = \"x\"] fn named(p6: Pair) {}\n\
        extern \"C\" fn foreign(p7: Pair) {}\n\
        trait T { fn m(p8: Pair); }\n\
        struct S; trait U { fn m(p9: Pair); } impl U for S { fn m(p9: Pair) {} }\n\
        impl S { fn own(p10: Pair) {} }";
    let probe = Probe::new(source);
    let size = |wanted: &str| probe.notes(wanted);
    let eight = || vec!["by_value_size:8".to_owned()];
    assert!(size("p1:Pair").is_empty(), "public in a library");
    assert_eq!(size("p2:super::Pair"), eight(), "public in a private module");
    assert_eq!(size("p3:Pair"), eight());
    assert_eq!(size("p4:Pair"), eight());
    assert!(size("p5:Pair").is_empty(), "a fixed symbol");
    assert!(size("p6:Pair").is_empty(), "a fixed symbol");
    assert!(size("p7:Pair").is_empty(), "an ABI");
    assert!(size("p8:Pair").is_empty(), "a trait method");
    assert!(size("p9:Pair").is_empty(), "an implementation of a trait");
    assert_eq!(size("p10:Pair"), eight());
}

#[test]
fn a_public_function_of_a_binary_is_free_to_change() {
    let main = "#[derive(Clone, Copy)] struct Pair { a: u32, b: u32 } pub fn go(p: Pair) {} fn main() {}";
    let found = Probe::of(&[("src/main.rs", main)], "src/main.rs").notes("p:Pair");
    assert_eq!(found, ["by_value_size:8".to_owned()]);
}

#[test]
fn an_impl_that_leaves_out_a_provided_method_is_marked() {
    let source = "trait Greet { fn name(&self) -> u8; fn hello(&self) -> u8 { 1 } }\n\
        trait Full { fn one(&self) {} }\n\
        trait Bare { fn one(&self); }\n\
        trait Old { #[deprecated] fn old(&self) {} #[doc(hidden)] fn hidden(&self) {} fn kept(&self) {} }\n\
        struct S;\n\
        impl Greet for S { fn name(&self) -> u8 { 1 } }\n\
        impl Full for S { fn one(&self) {} }\n\
        impl Bare for S { fn one(&self) {} }\n\
        impl Old for S { fn kept(&self) {} }\n\
        impl Iterator for S { type Item = u8; fn next(&mut self) -> Option<u8> { None } }";
    let probe = Probe::new(source);
    let marked = |wanted: &str| probe.facts(wanted).iter().any(|found| found.annotations.iter().any(|note| note == "missing_provided_methods"));
    let found = |wanted: &str| probe.facts(wanted).iter().filter(|found| found.ty.is_some()).count();
    assert!(found("Greet") >= 1 && marked("Greet"));
    assert!(found("Full") >= 1 && !marked("Full"));
    assert!(found("Bare") >= 1 && !marked("Bare"));
    assert!(found("Old") >= 1 && !marked("Old"), "a deprecated or hidden method is not for the implementor to write");
    assert!(marked("Iterator"));
    assert!(probe.has("Greet", "missing_provided_methods"));
}
