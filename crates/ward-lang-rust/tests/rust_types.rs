//! The compiler's facts of Rust files (#1276): the type of an expression, the function a call
//! reaches and the traits a type implements, answered from the rust-analyzer library crates behind
//! the `TypeFacts` port. The standard library sources are pinned by `rust-toolchain.toml`.
mod fact_project;

use fact_project::project;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, TypeRef};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::trees::text;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

fn expressions<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, String)>) {
    if matches!(node.kind.as_str(), "expression" | "pathExpression" | "literalExpression" | "typePath" | "type_" | "structPattern") {
        found.push((node, text(node)));
    }
    node.children.iter().for_each(|child| expressions(child, found));
}

/// The facts of each node of the file `at` whose text is `wanted`, by position.
fn facts_of(files: &[(&str, &str)], at: &str, wanted: &str) -> Vec<SpanFacts> {
    let (units, facts) = project(files);
    let unit = units.iter().find(|unit| unit.path() == at).expect("file");
    let tree = RustFrontend.parse(unit).tree;
    let mut all = Vec::new();
    expressions(&tree, &mut all);
    let spans: Vec<Span> = all.iter().map(|(node, _)| node.span).collect();
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Call, FactKind::Members]);
    let known = facts.facts_of(unit, &spans, &kinds);
    all.iter().filter(|(_, spelled)| spelled == wanted).map(|(node, _)| known.at(&node.span).clone()).collect()
}

fn display(ty: &TypeRef) -> String {
    if ty.arguments.is_empty() {
        return ty.name.clone();
    }
    format!("{}<{}>", ty.name, ty.arguments.iter().map(display).collect::<Vec<_>>().join(","))
}

fn one(source: &str, wanted: &str) -> Option<String> {
    let found = facts_of(&[("src/lib.rs", source)], "src/lib.rs", wanted);
    found.into_iter().next().and_then(|facts| facts.ty.as_ref().map(display))
}

#[test]
fn a_local_has_the_type_the_compiler_infers() {
    let source = "fn f() { let v: Vec<u8> = Vec::new(); let s = String::new(); let n = 3u16; v; s; n; }";
    assert_eq!(one(source, "v").as_deref(), Some("Vec<u8>"));
    assert_eq!(one(source, "s").as_deref(), Some("String"));
    assert_eq!(one(source, "n").as_deref(), Some("u16"));
}

#[test]
fn a_parameter_keeps_its_reference() {
    assert_eq!(one("fn f(x: &mut Vec<u8>) { x; }", "x").as_deref(), Some("&mut<Vec<u8>>"));
}

#[test]
fn a_binding_of_the_same_name_has_the_type_of_its_own_scope() {
    let source = "fn f(x: Vec<u8>) { for x in 0..3u8 { x; } }";
    assert_eq!(one(source, "x").as_deref(), Some("u8"));
}

#[test]
fn a_name_the_project_declares_is_not_the_standard_type() {
    let own = "struct Vec; fn f() { let v = Vec; v; }";
    assert_eq!(one(own, "v").as_deref(), Some("app::Vec"));
}

#[test]
fn a_type_the_compiler_cannot_settle_is_unknown() {
    assert_eq!(one("fn f() { let v = frob(); v; }", "v"), None);
    assert_eq!(one("fn f(x: Mystery) { x; }", "x"), None);
}

#[test]
fn methods_and_fields_of_the_projects_items_give_their_declared_types() {
    let source = "struct P { n: u32 } impl P { fn size(&self) -> usize { 1 } } fn f(p: P) { p.size(); p.n; }";
    assert_eq!(one(source, "p.size()").as_deref(), Some("usize"));
    assert_eq!(one(source, "p.n").as_deref(), Some("u32"));
}

#[test]
fn an_item_imported_from_another_file_resolves_by_module_path() {
    let files = [("src/lib.rs", "mod shapes; mod user;"), ("src/shapes.rs", "pub struct Sq { pub side: u8 }"), ("src/user.rs", "use crate::shapes::Sq; fn f(s: Sq) { s.side; }")];
    let found = facts_of(&files, "src/user.rs", "s.side");
    assert_eq!(found.into_iter().map(|facts| facts.ty.as_ref().map(display)).collect::<Vec<_>>(), vec![Some("u8".to_owned())]);
}

#[test]
fn a_method_the_type_lacks_is_unknown_and_a_cast_gives_its_target() {
    let source = "fn f(n: i64, v: Vec<u8>) { n as u8; v.frobnicate(); v.len(); u32::BITS; }";
    assert_eq!(one(source, "nasu8").as_deref(), Some("u8"));
    assert_eq!(one(source, "v.frobnicate()"), None);
    assert_eq!(one(source, "v.len()").as_deref(), Some("usize"));
    assert_eq!(one(source, "u32::BITS").as_deref(), Some("u32"));
}

#[test]
fn an_array_gives_its_length_and_a_reference_its_target() {
    let source = "fn f(a: [u8; 4], s: &[u8], p: *mut u8) { a; s; p; }";
    assert_eq!(one(source, "a").as_deref(), Some("[;4]<u8>"));
    assert_eq!(one(source, "s").as_deref(), Some("&<[]<u8>>"));
    assert_eq!(one(source, "p").as_deref(), Some("*mut<u8>"));
}

#[test]
fn no_project_facts_are_no_facts() {
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, "fn f() {}").expect("unit");
    let facts = CompilerFacts::new().facts_of(&unit, &[], &BTreeSet::from([FactKind::Type]));
    assert!(facts.is_empty());
}

#[test]
fn a_call_of_a_crate_the_compiler_has_no_sources_for_names_its_path_after_the_imports() {
    let source = "use regex::Regex; fn f() { Regex::new(\"(\"); }";
    let found = facts_of(&[("src/lib.rs", source)], "src/lib.rs", "Regex::new(\"(\")");
    let call = found[0].call.as_ref().expect("call");
    assert_eq!(call.declaring_type.as_ref().map(|t| t.name.as_str()), Some("regex::Regex"));
    assert_eq!(call.name, "new");
    assert_eq!(call.annotations, ["unresolved"]);
}

#[test]
fn a_path_to_a_variant_says_how_the_variant_holds_its_data() {
    let source = "enum E { A, B(u8), C { x: i32 } } fn f() { E::A; E::B; E::C; }";
    let notes = |wanted: &str| facts_of(&[("src/lib.rs", source)], "src/lib.rs", wanted)[0].annotations.clone();
    assert!(notes("E::B").contains(&"variant:tuple".to_owned()));
    assert!(!notes("E::A").contains(&"variant:tuple".to_owned()));
    assert!(!notes("E::C").contains(&"variant:tuple".to_owned()));
}

#[test]
fn a_call_gives_the_flags_of_the_function_it_reaches() {
    let source = "#[must_use] async fn g() -> u8 { 1 } fn f() { g(); }";
    let found = facts_of(&[("src/lib.rs", source)], "src/lib.rs", "g()");
    let call = found[0].call.as_ref().expect("call");
    assert_eq!(call.annotations, ["async", "must_use"]);
}

#[test]
fn a_standard_library_function_marked_must_use_gives_the_flag() {
    let source = "fn f(n: i32) { n.abs(); n.checked_add(1); n.to_string(); let _ = n; }";
    let flags = |wanted: &str| facts_of(&[("src/lib.rs", source)], "src/lib.rs", wanted)[0].call.as_ref().expect("call").annotations.clone();
    assert_eq!(flags("n.abs()"), ["must_use"]);
    assert_eq!(flags("n.checked_add(1)"), ["must_use"]);
}

#[test]
fn a_result_is_a_value_that_must_be_used() {
    let source = "fn g() -> Result<(), String> { Ok(()) } fn h() -> u8 { 1 } fn f() { g(); h(); }";
    let flags = |wanted: &str| facts_of(&[("src/lib.rs", source)], "src/lib.rs", wanted)[0].call.as_ref().expect("call").annotations.clone();
    assert_eq!(flags("g()"), ["must_use"]);
    assert!(flags("h()").is_empty());
}

#[test]
fn a_call_gives_the_types_of_the_parameters_after_self() {
    let source = "struct S; impl S { fn put(&self, a: &u8, b: &mut u8) {} } fn f(s: S, mut n: u8) { s.put(&n, &mut n); S::put(&s, &n, &mut n); }";
    let names = |wanted: &str| {
        let call = facts_of(&[("src/lib.rs", source)], "src/lib.rs", wanted)[0].call.clone().expect("call");
        call.parameters.iter().map(|p| p.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names("s.put(&n,&mutn)"), ["&", "&mut"]);
    assert_eq!(names("S::put(&s,&n,&mutn)"), ["&", "&", "&mut"]);
}

#[test]
fn an_iterator_is_told_from_a_collection() {
    let source = "fn f(v: Vec<u8>) { v.iter(); v; }";
    assert!(facts_of(&[("src/lib.rs", source)], "src/lib.rs", "v.iter()")[0].annotations.contains(&"trait:Iterator".to_owned()));
    assert!(!facts_of(&[("src/lib.rs", source)], "src/lib.rs", "v")[0].annotations.contains(&"trait:Iterator".to_owned()));
}

#[test]
fn an_expression_inside_a_macro_call_has_its_type() {
    let source = "fn f(v: Vec<u8>) { assert!(v.is_empty()); }";
    assert_eq!(one(source, "v").as_deref(), Some("Vec<u8>"));
}

#[test]
fn a_struct_pattern_gives_the_fields_of_its_struct() {
    let source = "pub struct P { pub x: u8, y: u8 } fn f(p: P) { let P { x, .. } = p; }";
    let found = facts_of(&[("src/lib.rs", source)], "src/lib.rs", "P{x,..}");
    let fields: Vec<(String, bool)> = found[0].members.as_ref().expect("members").fields.iter().map(|f| (f.name.clone(), f.annotations.contains(&"pub".to_owned()))).collect();
    assert_eq!(fields, [("x".to_owned(), true), ("y".to_owned(), false)]);
}

#[test]
fn the_digest_follows_the_declarations_and_not_the_bodies() {
    let digest = |source: &str| project(&[("src/lib.rs", source)]).1.project_digest();
    let base = digest("pub struct S { pub n: u8 } fn f() { let x = 1; }");
    assert_eq!(base, digest("pub struct S { pub n: u8 } fn f() { let x = 2; call(); }"));
    assert_ne!(base, digest("pub struct S { pub n: u16 } fn f() { let x = 1; }"));
    assert_ne!(base, digest("pub struct S { pub n: u8 } fn f(a: u8) { let x = 1; }"));
}

#[test]
fn a_path_through_a_module_the_file_declares_reaches_its_function() {
    let files = [("src/main.rs", "mod util; fn main() { let mut n = 1; util::read(&mut n); }"), ("src/util.rs", "pub fn read(v: &u32) -> u32 { *v }")];
    let found = facts_of(&files, "src/main.rs", "util::read(&mutn)");
    let call = found[0].call.as_ref().expect("call");
    assert_eq!(call.parameters.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["&"]);
}

#[test]
fn a_body_with_an_expression_the_compiler_cannot_type_gives_no_unit_type() {
    let unsettled = "use rustix::pty::openpt; pub fn open() -> Option<()> { let master = openpt(1)?; master; Some(()) }";
    let log = "fn log() {} fn run() { log(); }";
    assert_eq!(one(log, "log()").as_deref(), Some("()"));
    assert_eq!(one(unsettled, "master"), None);
}

#[test]
fn a_name_of_an_unresolved_type_takes_only_the_types_of_what_depends_on_it() {
    let parameter = "fn run(gate: &Missing) { let size = 3u16; size; let copy = gate; copy; let sum = size + 1; sum; }";
    assert_eq!(one(parameter, "size").as_deref(), Some("u16"));
    assert_eq!(one(parameter, "sum").as_deref(), Some("u16"));
    assert_eq!(one(parameter, "copy"), None);
    assert_eq!(one(parameter, "gate"), None);
    let annotated = "fn run() { let size = 3u16; size; let held: Missing = Default::default(); let other = held; other; }";
    assert_eq!(one(annotated, "size").as_deref(), Some("u16"));
    assert_eq!(one(annotated, "other"), None);
    let mixed = "fn run(gate: &Missing) { let mut total = 0u8; total; let item = gate; total = item; }";
    assert_eq!(one(mixed, "total"), None);
}

/// The notes of the expression `wanted` of `src/lib.rs`, in a package whose manifest is `manifest`.
fn notes_with_manifest(manifest: &str, source: &str, wanted: &str) -> Vec<String> {
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, source).expect("unit");
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), manifest.to_owned())]);
    let context = ProjectContext::new(vec![unit.clone()], manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial()));
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    let tree = RustFrontend.parse(&unit).tree;
    let mut all = Vec::new();
    expressions(&tree, &mut all);
    let spans: Vec<Span> = all.iter().map(|(node, _)| node.span).collect();
    let known = facts.facts_of(&unit, &spans, &BTreeSet::from([FactKind::Type]));
    all.iter().filter(|(_, spelled)| spelled == wanted).flat_map(|(node, _)| known.at(&node.span).annotations.clone()).filter(|note| note.starts_with("gate:")).collect()
}

#[test]
fn the_minimum_rust_version_of_the_package_decides_whether_chunks_exact_may_use_as_chunks() {
    let source = "pub fn words(bytes: &[u8]) -> usize { bytes.chunks_exact(4).count() }";
    let wanted = "bytes.chunks_exact(4)";
    let note = |version: &str| notes_with_manifest(&format!("[package]\nname = \"app\"\nedition = \"2021\"\n{version}"), source, wanted);
    assert_eq!(note(""), ["gate:chunks-exact"], "no version: the current toolchain");
    assert_eq!(note("rust-version = \"1.88\"\n"), ["gate:chunks-exact"]);
    assert!(note("rust-version = \"1.87.0\"\n").is_empty(), "as_chunks is newer than the package supports");
    assert_eq!(note("rust-version = \"latest\"\n"), ["gate:chunks-exact"], "a version that cannot be read counts as not stated");
}

/// How many format macros of `src/lib.rs` may capture inline, and the key of what the file reads,
/// in a project whose manifests are `manifests`.
fn captures_with_manifests(manifests: &[(&str, &str)], source: &str) -> (usize, String) {
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, source).expect("unit");
    let manifests = manifests.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    let context = ProjectContext::new(vec![unit.clone()], manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial()));
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    let mut all = Vec::new();
    let tree = RustFrontend.parse(&unit).tree;
    paths(&tree, &mut all);
    let spans: Vec<Span> = all.iter().map(|node| node.span).collect();
    let known = facts.facts_of(&unit, &spans, &BTreeSet::from([FactKind::Type]));
    let noted = spans.iter().filter(|span| known.at(span).annotations.iter().any(|note| note == "gate:inline-captures")).count();
    (noted, facts.unit_digest(&unit))
}

fn paths<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "simplePath" {
        found.push(node);
    }
    node.children.iter().for_each(|child| paths(child, found));
}

const PRINTS_AND_PANICS: &str = "pub fn show(n: u8, unknown: Mystery) { println!(\"{}\", n); panic!(\"{}\", n); }";

#[test]
fn the_version_and_edition_of_the_package_decide_which_format_macros_may_capture_inline() {
    let of = |package: &str| {
        let manifest = format!("[package]\nname = \"app\"\n{package}");
        captures_with_manifests(&[("Cargo.toml", &manifest)], PRINTS_AND_PANICS)
    };
    let old = of("edition = \"2021\"\nrust-version = \"1.57\"\n");
    let new = of("edition = \"2021\"\nrust-version = \"1.58\"\n");
    let edition_2018 = of("edition = \"2018\"\n");
    assert_eq!(old.0, 0, "inline captures are newer than the package supports");
    assert_eq!(new.0, 2);
    assert_eq!(of("edition = \"2021\"\n").0, 2, "no version: the current toolchain");
    assert_eq!(edition_2018.0, 1, "panic! prints a lone literal as it is before 2021");
    assert_ne!(old.1, new.1, "the version is part of the key of the file");
    assert_ne!(edition_2018.1, of("edition = \"2021\"\n").1, "the edition is part of the key of the file");
}

#[test]
fn an_inherited_version_decides_which_format_macros_may_capture_inline() {
    let of = |version: &str| {
        let root = format!("[workspace]\n[workspace.package]\nrust-version = \"{version}\"\n[package]\nname = \"app\"\nedition = \"2021\"\nrust-version.workspace = true\n");
        captures_with_manifests(&[("Cargo.toml", &root)], PRINTS_AND_PANICS)
    };
    assert_eq!(of("1.57").0, 0);
    assert_eq!(of("1.58").0, 2);
    assert_ne!(of("1.57").1, of("1.58").1);
}

fn parameters<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "functionParam" {
        found.push(node);
    }
    node.children.iter().for_each(|child| parameters(child, found));
}

/// The `needless-pass` notes of the parameter `wanted` of `src/lib.rs`, in a project of `files`.
fn pass_notes(files: &[(&str, &str)], wanted: &str) -> Vec<String> {
    let (units, facts) = project(files);
    let unit = units.iter().find(|unit| unit.path() == "src/lib.rs").expect("file");
    let tree = RustFrontend.parse(unit).tree;
    let mut all = Vec::new();
    parameters(&tree, &mut all);
    let spans: Vec<Span> = all.iter().map(|node| node.span).collect();
    let known = facts.facts_of(unit, &spans, &BTreeSet::from([FactKind::Type]));
    all.iter().filter(|node| text(node) == wanted).flat_map(|node| known.at(&node.span).annotations.clone()).filter(|note| note.starts_with("needless-pass:")).collect()
}

#[test]
fn a_function_pointer_taken_in_another_file_keeps_the_signature_of_the_function() {
    let owner = "mod other;\nfn count(names: Vec<String>) -> usize { names.len() }\npub fn run(names: Vec<String>) -> usize { count(names) }\n";
    let calls = "pub fn go(names: Vec<String>) -> usize { super::count(names) }\n";
    let pointer = "pub fn go() -> fn(Vec<String>) -> usize { super::count }\n";
    let wanted = "names:Vec<String>";
    assert_eq!(pass_notes(&[("src/lib.rs", "fn count(names: Vec<String>) -> usize { names.len() }\npub fn run(names: Vec<String>) -> usize { count(names) }\n")], wanted), ["needless-pass:by-value"], "alone");
    assert_eq!(pass_notes(&[("src/lib.rs", owner), ("src/other.rs", calls)], wanted), ["needless-pass:by-value"], "a call elsewhere changes nothing");
    assert!(pass_notes(&[("src/lib.rs", owner), ("src/other.rs", pointer)], wanted).is_empty(), "the pointer fixes the signature");
}

fn identifiers<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == "identifier" {
        found.push(node);
    }
    node.children.iter().for_each(|child| identifiers(child, found));
}

/// How many identifiers of `src/lib.rs` carry the `boxed-local` note.
fn boxed_local_count(source: &str) -> usize {
    let (units, facts) = project(&[("src/lib.rs", source)]);
    let unit = units.iter().find(|unit| unit.path() == "src/lib.rs").expect("file");
    let tree = RustFrontend.parse(unit).tree;
    let mut all = Vec::new();
    identifiers(&tree, &mut all);
    let spans: Vec<Span> = all.iter().map(|node| node.span).collect();
    let known = facts.facts_of(unit, &spans, &BTreeSet::from([FactKind::Type]));
    all.iter().flat_map(|node| known.at(&node.span).annotations.clone()).filter(|note| note == "gate:boxed-local").count()
}

#[test]
fn a_box_parameter_read_through_is_noted_only_in_a_function_the_author_owns() {
    assert_eq!(boxed_local_count("pub fn f(b: Box<i32>) -> i32 { *b + 1 }"), 1, "a free function");
    assert_eq!(boxed_local_count("pub trait T { fn f(b: Box<i32>) -> i32 { *b + 1 } }"), 0, "a default method of a trait declaration");
    assert_eq!(boxed_local_count("pub fn outer() -> i32 { fn inner(b: Box<i32>) -> i32 { *b + 1 } inner(Box::new(1)) }"), 0, "a function nested in a function");
    assert_eq!(boxed_local_count("pub trait T { fn f(b: Box<i32>) -> i32; } pub struct S; impl T for S { fn f(b: Box<i32>) -> i32 { *b + 1 } }"), 0, "a method of a trait impl");
    assert_eq!(boxed_local_count("pub struct S; impl S { pub fn f(b: Box<i32>) -> i32 { *b + 1 } }"), 1, "a method of an inherent impl");
}
