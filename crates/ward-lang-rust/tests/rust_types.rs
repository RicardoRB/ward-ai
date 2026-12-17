//! The type facts of Rust files (#681): what the source and the project's declarations state is
//! known, and anything else is unknown.
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::dependency::{RustCrate, RustProjectLayout};
use ward_lang_rust::domain::trees::text;
use ward_lang_rust::domain::types::RustTypeFacts;

fn expressions<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, String)>) {
    if node.kind == "expression" {
        found.push((node, text(node)));
    }
    node.children.iter().for_each(|child| expressions(child, found));
}

fn project(files: &[(&str, &str)]) -> (Vec<SourceUnit>, BTreeMap<String, SyntaxNode>, RustTypeFacts) {
    let layout = RustProjectLayout::new(vec![RustCrate { name: "app".to_owned(), source_directory: "src".to_owned() }]);
    let units: Vec<SourceUnit> = files.iter().map(|(path, source)| SourceUnit::new(*path, AnalysisLanguage::Rust, *source).expect("unit")).collect();
    let trees: BTreeMap<String, SyntaxNode> = units.iter().map(|unit| (unit.path().to_owned(), RustFrontend.parse(unit).tree)).collect();
    let facts = RustTypeFacts::of(layout, trees.clone());
    (units, trees, facts)
}

/// The facts of each expression of the file `at` whose text is `wanted`, by position.
fn facts_of(files: &[(&str, &str)], at: &str, wanted: &str) -> Vec<SpanFacts> {
    let (units, trees, facts) = project(files);
    let unit = units.iter().find(|unit| unit.path() == at).expect("file");
    let mut all = Vec::new();
    expressions(&trees[at], &mut all);
    let spans: Vec<Span> = all.iter().map(|(node, _)| node.span).collect();
    let known = facts.facts_of(unit, &spans, &BTreeSet::from([FactKind::Type, FactKind::Call]));
    all.iter().filter(|(_, spelled)| spelled == wanted).map(|(node, _)| known.at(&node.span).clone()).collect()
}

/// The display type of each expression of the file `at` whose text is `wanted`, by position.
fn types_of(files: &[(&str, &str)], at: &str, wanted: &str) -> Vec<Option<String>> {
    facts_of(files, at, wanted).into_iter().map(|facts| facts.ty.as_ref().map(display)).collect()
}

fn display(ty: &ward_analysis_api::domain::types::TypeRef) -> String {
    if ty.arguments.is_empty() {
        return ty.name.clone();
    }
    format!("{}<{}>", ty.name, ty.arguments.iter().map(display).collect::<Vec<_>>().join(","))
}

fn one(source: &str, wanted: &str) -> Option<String> {
    types_of(&[("src/lib.rs", source)], "src/lib.rs", wanted).into_iter().next().flatten()
}

#[test]
fn a_local_has_the_type_its_annotation_or_constructor_states() {
    let source = "fn f() { let v: Vec<u8> = Vec::new(); let s = String::new(); v; s; }";
    assert_eq!(one(source, "v").as_deref(), Some("Vec<u8>"));
    assert_eq!(one(source, "s").as_deref(), Some("String"));
}

#[test]
fn a_parameter_keeps_its_reference() {
    assert_eq!(one("fn f(x: &mut Vec<u8>) { x; }", "x").as_deref(), Some("&mut<Vec<u8>>"));
}

#[test]
fn a_binding_of_the_same_name_hides_the_earlier_type() {
    let hidden = "fn f(x: Vec<u8>) { for x in other() { x; } }";
    assert_eq!(one(hidden, "x"), None);
    let later = "fn f() { let v: Vec<u8> = Vec::new(); let v = frob(); v; }";
    assert_eq!(one(later, "v"), None);
    let closure = "fn f() { let v: Vec<u8> = Vec::new(); let g = |v| v; }";
    assert_eq!(one(closure, "v"), None);
}

#[test]
fn a_name_the_file_declares_is_not_the_standard_type() {
    let own = "struct Vec; fn f() { let v = Vec::new(); v; }";
    assert_eq!(one(own, "v"), None);
    let globbed = "use other::*; fn f() { let v = Vec::new(); v; }";
    assert_eq!(one(globbed, "v"), None, "a glob of the project may bring its own Vec");
    let std_glob = "use std::collections::*; fn f() { let v = Vec::new(); v; }";
    assert_eq!(one(std_glob, "v").as_deref(), Some("Vec"));
}

#[test]
fn a_generic_name_is_unknown() {
    assert_eq!(one("fn f<T>(x: T) { x; }", "x"), None);
    assert_eq!(one("struct S<T>(T); impl<T> S<T> { fn m(&self, x: T) { x; } }", "x"), None);
}

#[test]
fn methods_and_fields_of_the_projects_items_give_their_declared_types() {
    let source = "struct P { n: u32 } impl P { fn size(&self) -> usize { 1 } } fn f(p: P) { p.size(); p.n; }";
    assert_eq!(one(source, "p.size()").as_deref(), Some("usize"));
    assert_eq!(one(source, "p.n").as_deref(), Some("u32"));
}

#[test]
fn an_item_imported_from_another_file_resolves_by_module_path() {
    let files = [("src/lib.rs", "mod shapes;"), ("src/shapes.rs", "pub struct Sq { pub side: u8 }"), ("src/main_user.rs", "use crate::shapes::Sq; fn f(s: Sq) { s.side; }")];
    let found = types_of(&files, "src/main_user.rs", "s.side");
    assert_eq!(found, vec![Some("u8".to_owned())]);
}

#[test]
fn an_unknown_method_and_a_cast_are_told_apart() {
    let source = "fn f(n: i64, v: Vec<u8>) { n as u8; v.frobnicate(); v.len(); u32::BITS; }";
    assert_eq!(one(source, "nasu8").as_deref(), Some("u8"));
    assert_eq!(one(source, "v.frobnicate()"), None);
    assert_eq!(one(source, "v.len()").as_deref(), Some("usize"));
    assert_eq!(one(source, "u32::BITS").as_deref(), Some("u32"));
}

#[test]
fn no_project_facts_are_no_facts() {
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, "fn f() {}").expect("unit");
    let facts = RustTypeFacts::new().facts_of(&unit, &[], &BTreeSet::from([FactKind::Type]));
    assert!(facts.is_empty());
    let _: &UnitTypeFacts = &facts;
}

#[test]
fn a_call_of_a_type_the_project_does_not_hold_names_its_path_after_the_imports() {
    let source = "use regex::Regex; fn f() { Regex::new(\"(\"); }";
    let found = facts_of(&[("src/lib.rs", source)], "src/lib.rs", "Regex::new(\"(\")");
    let call = found[0].call.as_ref().expect("call");
    assert_eq!(call.declaring_type.as_ref().map(|t| t.name.as_str()), Some("regex::Regex"));
    assert_eq!(call.name, "new");
}

#[test]
fn a_path_to_a_variant_says_how_the_variant_holds_its_data() {
    let source = "enum E { A, B(u8), C { x: i32 } } fn f() { E::A; E::B; E::C; }";
    let notes = |wanted: &str| facts_of(&[("src/lib.rs", source)], "src/lib.rs", wanted)[0].annotations.clone();
    assert!(notes("E::A").contains(&"variant:unit".to_owned()));
    assert!(notes("E::B").contains(&"variant:tuple".to_owned()));
    assert!(notes("E::C").contains(&"variant:struct".to_owned()));
}

#[test]
fn a_call_gives_the_flags_of_the_function_it_reaches() {
    let source = "#[must_use] async fn g() -> u8 { 1 } fn f() { g(); }";
    let found = facts_of(&[("src/lib.rs", source)], "src/lib.rs", "g()");
    let call = found[0].call.as_ref().expect("call");
    assert_eq!(call.annotations, ["must_use", "async"]);
}

#[test]
fn the_digest_follows_the_declarations_and_not_the_bodies() {
    let digest = |source: &str| project(&[("src/lib.rs", source)]).2.project_digest();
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
