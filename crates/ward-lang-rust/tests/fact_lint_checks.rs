//! The checks that read the type facts of a file (#1280, #1281), run on small sources with the facts written by
//! hand: each reports a place only where the notes and types of the facts say so.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckProvider, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::application::checks::RustCheckProvider;
use ward_lang_rust::domain::fact_lints as lints;
use ward_lang_rust::domain::trees::text;

/// A fact written for every node of a kind whose text, with no spaces, is the given one.
type Spec = (&'static str, String, SpanFacts);

fn spec(kind: &'static str, written: &str, facts: SpanFacts) -> Spec {
    (kind, written.to_owned(), facts)
}

fn ty(name: &str) -> TypeRef {
    TypeRef::of(name).expect("type")
}

fn ty_of(name: &str, arguments: Vec<TypeRef>) -> TypeRef {
    TypeRef { arguments, ..ty(name) }
}

/// `depth` references around `inner`.
fn refs(depth: usize, inner: TypeRef) -> TypeRef {
    (0..depth).fold(inner, |held, _| ty_of("&", vec![held]))
}

fn typed(name: &str) -> SpanFacts {
    SpanFacts { ty: Some(ty(name)), ..SpanFacts::default() }
}

fn of_type(held: TypeRef) -> SpanFacts {
    SpanFacts { ty: Some(held), ..SpanFacts::default() }
}

fn noted(note: &str) -> SpanFacts {
    SpanFacts { annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

fn typed_noted(name: &str, note: &str) -> SpanFacts {
    SpanFacts { ty: Some(ty(name)), annotations: vec![note.to_owned()], ..SpanFacts::default() }
}

fn collect<'a>(node: &'a SyntaxNode, kind: &str, wanted: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind && text(node) == wanted {
        found.push(node);
    }
    node.children.iter().for_each(|part| collect(part, kind, wanted, found));
}

/// The lines of the places `check` reports in `source`, given the facts of `specs`.
fn run(check: &dyn RuleCheck, source: &str, specs: &[Spec]) -> Vec<usize> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let mut facts = BTreeMap::new();
    for (kind, written, known) in specs {
        let wanted: String = written.split_whitespace().collect();
        let mut nodes = Vec::new();
        collect(&tree, kind, &wanted, &mut nodes);
        assert!(!nodes.is_empty(), "no {kind} spelled {wanted}");
        nodes.into_iter().for_each(|node| {
            facts.insert(UnitTypeFacts::key(&node.span), known.clone());
        });
    }
    let types = UnitTypeFacts::new(facts);
    check.matches_typed(&tree, &unit, &types).iter().filter_map(|found| found.span.map(|span| span.start_line())).collect()
}

/// The facts of a cast `x{row} as {to}` of an operand of type `from`.
fn cast_specs(rows: &[(&str, &str)]) -> Vec<Spec> {
    rows.iter()
        .enumerate()
        .flat_map(|(row, (from, to))| [spec("expression", &format!("x{row}"), typed(from)), spec("expression", &format!("x{row} as {to}"), typed(to))])
        .collect()
}

/// A function with one `let _ = x{row} as {to};` for each row, on the lines from the second on.
fn casts_source(rows: &[(&str, &str)]) -> String {
    let lets: String = rows.iter().enumerate().map(|(row, (_, to))| format!("    let _ = x{row} as {to};\n")).collect();
    format!("fn f() {{\n{lets}}}\n")
}

/// The lines (the second on) of the rows that `check` reports.
fn reported_rows(check: &dyn RuleCheck, rows: &[(&str, &str)]) -> Vec<usize> {
    run(check, &casts_source(rows), &cast_specs(rows))
}

const LINE_OF_FIRST_ROW: usize = 2;

fn lines_of(rows: &[bool]) -> Vec<usize> {
    rows.iter().enumerate().filter(|(_, wanted)| **wanted).map(|(row, _)| row + LINE_OF_FIRST_ROW).collect()
}

#[test]
fn a_cast_to_a_wider_integer_is_lossless_only_where_from_exists_on_every_target() {
    let rows = [
        ("u8", "u16", true),
        ("u32", "u64", true),
        ("u64", "u32", false),
        ("u8", "i16", true),
        ("i8", "u16", false),
        ("u8", "usize", true),
        ("u16", "usize", true),
        ("u32", "usize", false),
        ("i8", "usize", false),
        ("u8", "isize", true),
        ("i8", "isize", true),
        ("i16", "isize", true),
        ("u16", "isize", false),
        ("i32", "isize", false),
        ("usize", "u128", false),
        ("usize", "u64", false),
        ("isize", "i128", false),
        ("u128", "usize", false),
    ];
    let casts: Vec<(&str, &str)> = rows.iter().map(|(from, to, _)| (*from, *to)).collect();
    let wanted: Vec<bool> = rows.iter().map(|(_, _, lossless)| *lossless).collect();
    assert_eq!(reported_rows(&*lints::cast_lossless("m".to_owned()), &casts), lines_of(&wanted));
}

#[test]
fn a_cast_between_integers_floats_and_bools_is_lossless_by_the_from_impls_of_the_standard_library() {
    let rows = [
        ("u8", "f32", true),
        ("i16", "f32", true),
        ("u32", "f32", false),
        ("u32", "f64", true),
        ("i32", "f64", true),
        ("i64", "f64", false),
        ("bool", "u8", true),
        ("bool", "f64", true),
        ("f32", "f64", true),
        ("f64", "f32", false),
        ("f32", "u8", false),
        ("u8", "char", false),
    ];
    let casts: Vec<(&str, &str)> = rows.iter().map(|(from, to, _)| (*from, *to)).collect();
    let wanted: Vec<bool> = rows.iter().map(|(_, _, lossless)| *lossless).collect();
    assert_eq!(reported_rows(&*lints::cast_lossless("m".to_owned()), &casts), lines_of(&wanted));
}

#[test]
fn a_cast_inside_a_constant_context_is_never_reported_but_one_outside_is() {
    let source = "fn f(a: u8) -> u16 {\n    a as u16\n}\nconst C: u16 = A as u16;\nstatic S: u16 = A as u16;\nconst fn g(a: u8) -> u16 {\n    a as u16\n}\nenum E {\n    X = A as isize,\n}\nfn h(a: u8, n: u8) {\n    let _ = [\n        a as u16;\n        n as usize\n    ];\n}\nfn k(b: u8) -> u16 {\n    b as u16\n}\n";
    let specs: Vec<Spec> = vec![
        spec("expression", "a", typed("u8")),
        spec("expression", "A", typed("u8")),
        spec("expression", "b", typed("u8")),
        spec("expression", "n", typed("u8")),
        spec("expression", "a as u16", typed("u16")),
        spec("expression", "b as u16", typed("u16")),
        spec("expression", "A as u16", typed("u16")),
        spec("expression", "A as isize", typed("isize")),
        spec("expression", "n as usize", typed("usize")),
    ];
    let reported = run(&*lints::cast_lossless("m".to_owned()), source, &specs);
    assert_eq!(reported, [2, 14, 19]);
}

#[test]
fn a_literal_operand_and_an_inferred_target_are_not_reported_as_lossless() {
    let source = "fn f(a: u8) {\n    let _ = 3 as u16;\n    let _ = -3 as i16;\n    let _ = a as _;\n    let _ = a as u16;\n}\n";
    let specs: Vec<Spec> = vec![
        spec("expression", "3", typed("u8")),
        spec("expression", "3 as u16", typed("u16")),
        spec("expression", "-3", typed("i8")),
        spec("expression", "-3 as i16", typed("i16")),
        spec("expression", "a", typed("u8")),
        spec("expression", "a as _", typed("u16")),
        spec("expression", "a as u16", typed("u16")),
    ];
    assert_eq!(run(&*lints::cast_lossless("m".to_owned()), source, &specs), [5]);
}

#[test]
fn an_enum_cast_to_an_integer_narrower_than_its_discriminants_is_reported() {
    let rows = [(16, "u8", true), (16, "u16", false), (16, "u32", false), (32, "u16", true), (8, "u8", false), (64, "i32", true), (64, "Foo", false)];
    let source = casts_source(&rows.map(|(_, to, _)| ("E", to)));
    let specs: Vec<Spec> = rows
        .iter()
        .enumerate()
        .map(|(row, (bits, to, _))| {
            let written = format!("x{row} as {to}");
            spec("expression", &written, typed_noted(to, &format!("enum_cast_bits:{bits}")))
        })
        .collect();
    let wanted: Vec<bool> = rows.iter().map(|(_, _, truncates)| *truncates).collect();
    assert_eq!(run(&*lints::cast_enum_truncation("m".to_owned()), &source, &specs), lines_of(&wanted));
}

#[test]
fn a_note_of_an_enum_cast_on_something_that_is_not_a_cast_is_ignored() {
    let source = "fn f() {\n    let _ = x0;\n}\n";
    let specs: Vec<Spec> = vec![spec("expression", "x0", typed_noted("u8", "enum_cast_bits:64"))];
    assert!(run(&*lints::cast_enum_truncation("m".to_owned()), source, &specs).is_empty());
}

#[test]
fn a_pointer_cast_to_a_larger_alignment_is_reported_by_as_and_by_cast() {
    let notes = ["1:4", "4:1", "4:4", "2:8", "x:4", "4"];
    let lets: String = (0..notes.len()).map(|row| format!("    let _ = p{row} as *const u32;\n")).collect();
    let source = format!("fn f() {{\n{lets}    let _ = q.cast::<u32>();\n    let _ = r.cast::<u32>();\n    let _ = s.cast(1);\n}}\n");
    let mut specs: Vec<Spec> = notes
        .iter()
        .enumerate()
        .map(|(row, note)| {
            let written = format!("p{row} as *const u32");
            spec("expression", &written, noted(&format!("ptr_cast_align:{note}")))
        })
        .collect();
    specs.push(spec("expression", "q.cast::<u32>()", noted("ptr_cast_align:1:8")));
    specs.push(spec("expression", "r.cast::<u32>()", noted("ptr_cast_align:8:1")));
    specs.push(spec("expression", "s.cast(1)", noted("ptr_cast_align:1:8")));
    let last = notes.len() + LINE_OF_FIRST_ROW;
    assert_eq!(run(&*lints::cast_ptr_alignment("m".to_owned()), &source, &specs), [2, 5, last]);
}

#[test]
fn a_slice_pointer_cast_between_element_sizes_is_reported_when_both_sizes_are_known() {
    let notes = ["4:8", "8:4", "4:4", "0:4", "4:0", "0:0", "x:4"];
    let rows: Vec<(&str, &str)> = notes.iter().map(|_| ("p", "*const [u8]")).collect();
    let source = casts_source(&rows);
    let specs: Vec<Spec> = (0..notes.len())
        .map(|row| {
            let written = format!("x{row} as *const [u8]");
            spec("expression", &written, noted(&format!("slice_cast_size:{}", notes[row])))
        })
        .collect();
    assert_eq!(run(&*lints::cast_slice_different_sizes("m".to_owned()), &source, &specs), [2, 3]);
}

#[test]
fn an_enum_is_large_when_its_two_largest_variants_differ_by_the_limit_or_more() {
    let notes = ["500:100", "300:100", "299:100", "100:100", "250:0", "x:1"];
    let source: String = (0..notes.len()).map(|row| format!("enum E{row} {{\n    A,\n}}\n")).collect();
    let specs: Vec<Spec> = (0..notes.len())
        .map(|row| {
            let written = format!("enumE{row}{{A,}}");
            spec("enumeration", &written, noted(&format!("enum_variant_sizes:{}", notes[row])))
        })
        .collect();
    let lines_per_enum = 3;
    let reported = run(&*lints::large_enum_variant("m".to_owned()), &source, &specs);
    assert_eq!(reported, [1, 1 + lines_per_enum, 1 + lines_per_enum * 4]);
}

fn with_call(target: Option<CallTarget>) -> SpanFacts {
    SpanFacts { call: target, ..SpanFacts::default() }
}

fn target(declaring: Option<&str>, notes: &[&str]) -> CallTarget {
    CallTarget { declaring_type: declaring.map(ty), annotations: notes.iter().map(|note| (*note).to_owned()).collect(), ..CallTarget::default() }
}

#[test]
fn a_dereferenced_reference_receiver_of_a_method_of_the_type_itself_is_reported() {
    let rows: [(Option<CallTarget>, &str, bool); 9] = [
        (Some(target(Some("Vec"), &[])), "&", true),
        (Some(target(Some("Vec"), &[])), "&mut", true),
        (Some(target(Some("Vec"), &["other"])), "&", true),
        (Some(target(None, &[])), "&", false),
        (Some(target(Some("Vec"), &["unresolved"])), "&", false),
        (Some(target(Some("Vec"), &["trait-fn:Clone"])), "&", false),
        (Some(target(Some("Vec"), &[])), "Box", false),
        (None, "&", false),
        (Some(target(Some("Vec"), &[])), "Unknown", false),
    ];
    let lets: String = (0..rows.len()).map(|row| format!("    let _ = (*r{row}).len();\n")).collect();
    let source = format!("fn f() {{\n{lets}}}\n");
    let mut specs: Vec<Spec> = Vec::new();
    for (row, (call, operand, _)) in rows.iter().enumerate() {
        let operand_name = format!("r{row}");
        let call_text = format!("(*r{row}).len()");
        specs.push(spec("expression", &call_text, with_call(call.clone())));
        if *operand != "Unknown" {
            specs.push(spec("expression", &operand_name, typed(operand)));
        }
    }
    let wanted: Vec<bool> = rows.iter().map(|(_, _, reported)| *reported).collect();
    assert_eq!(run(&*lints::explicit_auto_deref("m".to_owned()), &source, &specs), lines_of(&wanted));
}

#[test]
fn a_to_string_on_two_or_more_references_to_a_type_with_its_own_to_string_is_reported() {
    let cow_str = ty_of("Cow", vec![ty("str")]);
    let cow_bytes = ty_of("Cow", vec![ty("[]")]);
    let rows: Vec<(TypeRef, Option<&str>, bool)> = vec![
        (refs(2, ty("String")), Some("std_method"), true),
        (refs(2, ty("str")), Some("std_method"), true),
        (refs(2, cow_str.clone()), Some("std_method"), true),
        (refs(3, ty("String")), Some("std_method"), true),
        (refs(2, cow_bytes), Some("std_method"), false),
        (refs(2, ty("Cow")), Some("std_method"), false),
        (refs(2, ty("i32")), Some("std_method"), false),
        (refs(1, ty("String")), Some("std_method"), false),
        (ty("String"), Some("std_method"), false),
        (refs(1, cow_str), Some("std_method"), false),
        (refs(2, ty("String")), None, false),
        (refs(2, ty("String")), Some("other"), false),
    ];
    let lets: String = (0..rows.len()).map(|row| format!("    let _ = s{row}.to_string();\n")).collect();
    let source = format!("fn f() {{\n{lets}}}\n");
    let mut specs: Vec<Spec> = Vec::new();
    for (row, (held, note, _)) in rows.iter().enumerate() {
        let receiver = format!("s{row}");
        let call = format!("s{row}.to_string()");
        specs.push(spec("expression", &receiver, of_type(held.clone())));
        specs.push(spec("expression", &call, note.map_or_else(SpanFacts::default, noted)));
    }
    let wanted: Vec<bool> = rows.iter().map(|(_, _, reported)| *reported).collect();
    assert_eq!(run(&*lints::inefficient_to_string("m".to_owned()), &source, &specs), lines_of(&wanted));
}

const FACT_CHECKS: [(&str, &str, &str, &str); 3] = [
    ("rust-needless-pass-by-ref-mut", "functionParam", "a:&mutu8", "needless-pass:ref-mut"),
    ("rust-needless-pass-by-value", "functionParam", "a:u8", "needless-pass:by-value"),
    ("rust-transmute-undefined-repr", "expression", "transmute(a)", "transmute:undefined-repr"),
];

#[test]
fn the_parameter_and_transmute_checks_are_registered_and_report_the_places_their_note_marks() {
    let provider = RustCheckProvider.checks();
    for (name, kind, spelled, note) in FACT_CHECKS {
        let factory = provider.get(name).unwrap_or_else(|| panic!("{name} is registered"));
        let body = RuleBody::parse(&format!("check = \"{name}\"\nmessage = \"m\"\n")).expect("body");
        let BuiltCheck::Unit(check) = factory.create(&body).expect("check") else { panic!("a unit check") };
        assert!(!check.needs().node_kinds.is_empty(), "{name} reads facts");
        let source = "fn f(a: &mut u8) {\n}\nfn g(a: u8) {\n    transmute(a);\n}\n";
        let marked: Vec<Spec> = vec![spec(kind, spelled, noted(note))];
        assert_eq!(run(&*check, source, &marked).len(), 1, "{name} reports the marked place");
        let unmarked: Vec<Spec> = vec![spec(kind, spelled, SpanFacts::default())];
        assert!(run(&*check, source, &unmarked).is_empty(), "{name} reports nothing without its note");
    }
}

#[test]
fn a_slice_bound_by_a_match_arm_is_reported_when_every_use_is_a_small_literal_index() {
    let source = "fn f(v: &[u8], i: usize) -> u8 {\n    match v {\n        s => s[0],\n        t => t[1] + t[2],\n        u => u[0] + u[i],\n        w => w[0] + w[3],\n        x => x[0] + x.len(),\n        y => 0,\n    }\n}\n";
    let slice = of_type(ty_of("&", vec![ty("[]")]));
    let mut specs: Vec<Spec> = Vec::new();
    for name in ["s", "t", "u", "w", "x"] {
        specs.push(spec("expression", name, slice.clone()));
    }
    let reported = run(&*lints::index_refutable_slice("m".to_owned()), source, &specs);
    assert_eq!(reported, [3, 4]);
}

#[test]
fn a_slice_binding_is_not_reported_when_it_is_not_a_shared_slice_reference() {
    let source = "fn f(v: &mut [u8]) -> u8 {\n    match v {\n        s => s[0],\n        t => t[0],\n        u => u[0],\n    }\n}\n";
    let specs: Vec<Spec> = vec![
        spec("expression", "s", of_type(ty_of("&mut", vec![ty("[]")]))),
        spec("expression", "t", of_type(ty_of("&", vec![ty("Vec")]))),
    ];
    assert!(run(&*lints::index_refutable_slice("m".to_owned()), source, &specs).is_empty());
}

#[test]
fn a_binding_of_the_last_arm_and_of_each_arm_is_scoped_to_its_own_arm() {
    let source = "fn f(v: &[u8]) -> u8 {\n    match v {\n        s => 0,\n        t => s[0] + t[0],\n        u => u[0],\n    }\n}\n";
    let slice = of_type(ty_of("&", vec![ty("[]")]));
    let specs: Vec<Spec> = vec![spec("expression", "s", slice.clone()), spec("expression", "t", slice.clone()), spec("expression", "u", slice)];
    assert_eq!(run(&*lints::index_refutable_slice("m".to_owned()), source, &specs), [4, 5]);
}
