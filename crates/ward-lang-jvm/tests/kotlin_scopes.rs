//! The Kotlin scope analysis on small sources: where bindings and references land, and the dump of
//! every Kotlin fixture against the committed golden of the Kotlin `ScopeDump` of 0.12.x.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::ScopeAnalysis;
use ward_analysis_api::domain::scope::{UnitScopes, dump};
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess, ScopeKind};
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;

fn scopes_of(text: &str) -> Arc<UnitScopes> {
    let tree = KotlinFrontend::shape_text(text).expect("a valid file");
    let unit = SourceUnit::new("a.kt", AnalysisLanguage::Kotlin, text).expect("unit");
    let none = |_: &BTreeSet<String>| BTreeSet::new();
    KotlinScopes::new(Arc::new(none)).analyze(&unit, &tree)
}

#[test]
fn a_parameter_and_a_local_live_in_their_function_and_block() {
    let scopes = scopes_of("fun f(a: Int) {\n    var b = a\n    b += 1\n}\n");
    let function = scopes
        .scopes()
        .iter()
        .find(|s| s.kind == ScopeKind::Function)
        .expect("function scope");
    assert_eq!(function.bindings[0].name, "a");
    assert_eq!(function.bindings[0].kind, BindingKind::Parameter);
    let local = scopes
        .bindings()
        .into_iter()
        .find(|b| b.name == "b")
        .expect("local b");
    assert_eq!(scopes.scopes()[local.scope].kind, ScopeKind::Block);
    let accesses: Vec<ReferenceAccess> = scopes.uses_of(local).iter().map(|r| r.access).collect();
    assert_eq!(
        accesses,
        [
            ReferenceAccess::Write,
            ReferenceAccess::Read,
            ReferenceAccess::Write
        ]
    );
}

#[test]
fn a_lambda_without_parameters_declares_it_and_an_extension_is_open() {
    let scopes = scopes_of("fun String.g() = listOf(1).map { it + length }\n");
    let lambda = scopes
        .scopes()
        .iter()
        .find(|s| s.kind == ScopeKind::Lambda)
        .expect("lambda scope");
    assert!(lambda.open);
    assert_eq!(lambda.bindings[0].name, "it");
    let function = scopes
        .scopes()
        .iter()
        .find(|s| s.kind == ScopeKind::Function)
        .expect("function scope");
    assert!(function.open);
}

#[test]
fn every_fixture_gives_the_kotlin_dump() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-lang-jvm/src/test/resources/scopes/kotlin");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".kt"))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let source = fs::read_to_string(folder.join(&name)).unwrap();
        let golden = fs::read_to_string(folder.join(name.replace(".kt", ".scopes"))).unwrap();
        assert_eq!(dump(&scopes_of(&source)), golden, "{name}");
    }
}
