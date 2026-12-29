//! The registered attributes (see `tools.rs`): the facts are those of the database without them,
//! and no attribute is left for the name resolution to take one at a time.
use super::*;
use crate::infrastructure::facts::CompilerFacts;
use ra_ap_hir::{self as hir, crate_def_map};
use ra_ap_hir_def::nameres::diagnostics::DefDiagnosticKind;
use ra_ap_ide_db::base_db::all_crates;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, ProjectContext, WorkLimit};

struct NoFrontend;

impl LanguageFrontend for NoFrontend {
    fn parse(&self, _: &SourceUnit) -> ParseResult {
        ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span")), diagnostics: Vec::new() }
    }
}

const MACROS: &str = "#[proc_macro_attribute]
pub fn traced(_: u8, item: u8) -> u8 {
    item
}
";

/// Attributes of a macro crate and of libraries that are not loaded, on items, a module, a method
/// and a trait item; one that shares its first segment with a module; a built-in one renamed.
const APP: &str = "mod arg;
use core::prelude::v1::test as check;
use macros::traced;
use salsa::tracked;
use std::rc::Rc;

#[traced]
fn first() {}
#[traced]
fn second() {
    first();
}
#[salsa::tracked]
struct Third;
#[tracked(returns)]
pub fn fourth(third: Third) -> u8 {
    1_u8.clone()
}
#[arg::missing]
pub fn fifth() -> usize {
    arg::helper().len()
}
#[gated]
mod inner;
fn dead() {}
pub struct Holder;
impl Holder {
    #[traced]
    fn method(&self) {}
}
pub trait Named {
    #[traced]
    fn name() {}
}
#[cfg_attr(test, serde(rename))]
pub enum Sixth {}
#[check]
fn checked() {
    second();
}
macro_rules! made {
    ($name:ident) => {
        #[traced]
        fn $name() {}
    };
}
made!(seventh);
";

fn project() -> Option<(Project, Vec<SourceUnit>)> {
    workspace::library_directory()?;
    let files = [
        ("macros/src/lib.rs", MACROS),
        ("src/arg.rs", "pub fn helper() -> Vec<u8> {\n    Vec::new()\n}\n"),
        ("src/inner.rs", "use std::cell::Cell;\nuse super::Holder;\n\n#[serde(default)]\nstruct Read;\n\n#[traced]\nfn eighth(holder: Holder) {}\n"),
        ("src/lib.rs", APP),
    ];
    let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Rust, *text).expect("unit")).collect();
    let manifests = [
        ("Cargo.toml", "[package]\nname = \"app\"\nedition = \"2021\"\n[dependencies]\nmacros = { path = \"macros\" }\n"),
        ("macros/Cargo.toml", "[package]\nname = \"macros\"\nedition = \"2021\"\n[lib]\nproc-macro = true\n"),
    ];
    let manifests = manifests.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(NoFrontend), Arc::new(WorkLimit::serial()));
    let facts = CompilerFacts::new();
    Some((Project::new(units.clone(), &context, facts.library), units))
}

/// The session as `load` makes it, but without the registered attributes.
fn unregistered(project: &Project) -> Session {
    let units: Vec<(&str, &str)> = project.units.iter().map(|unit| (unit.path(), unit.text())).collect();
    let loaded = workspace::load(&units, &project.manifests, project.toolchain()).expect("loaded");
    Session { db: Mutex::new(loaded.db), files: loaded.files }
}

/// What `question` gives of a handle of the database.
fn ask<R>(session: &Session, question: impl FnOnce(&RootDatabase) -> R) -> R {
    let db = session.db.lock().unwrap_or_else(PoisonError::into_inner).clone();
    question(&db)
}

fn answers(project: &Project, units: &[SourceUnit]) -> Vec<String> {
    let parts = units.iter().flat_map(|unit| [Part::Resolution, Part::Typed].map(|part| (unit, part)));
    parts.map(|(unit, part)| format!("{} {} {:?}", unit.path(), part.name(), project.worked_out(unit, part).expect("answer"))).collect()
}

/// How many macro calls, attributes among them, the name tables of the project's crates left.
fn left_unresolved(project: &Project) -> usize {
    let session = project.session().expect("session");
    ask(session, |db| {
        let crates = all_crates(db);
        let local = crates.iter().filter(|krate| krate.data(db).origin.is_local());
        let diagnostics = hir::attach_db(db, || local.flat_map(|krate| crate_def_map(db, *krate).diagnostics()).filter(|found| matches!(found.kind, DefDiagnosticKind::UnresolvedMacroCall { .. })).count());
        diagnostics
    })
}

#[test]
fn the_registered_attributes_change_no_fact() {
    let (Some((registered, units)), Some((plain, _))) = (project(), project()) else { return };
    assert!(plain.session.set(Some(unregistered(&plain))).is_ok());
    let expected = answers(&plain, &units);
    let got = answers(&registered, &units);
    assert_eq!(got, expected);
    assert!(expected.iter().any(|facts| facts.contains("UnusedImport")), "{expected:?}");
    assert!(expected.iter().any(|facts| facts.contains("UnusedItem")), "{expected:?}");
    assert!(expected.iter().any(|facts| facts.contains("CloneOnCopy")), "{expected:?}");
}

/// Each attribute left unresolved costs a round of the name resolution of its crate.
#[test]
fn no_attribute_is_left_for_the_name_resolution_to_take_one_at_a_time() {
    let (Some((registered, _)), Some((plain, _))) = (project(), project()) else { return };
    assert!(plain.session.set(Some(unregistered(&plain))).is_ok());
    assert!(left_unresolved(&plain) > 5);
    assert_eq!(left_unresolved(&registered), 0);
}

#[test]
fn the_names_are_registered_with_every_crate_of_the_project_only() {
    let Some((registered, _)) = project() else { return };
    let session = registered.session().expect("session");
    let attributes = ask(session, |db| {
        let crates = all_crates(db);
        crates.iter().map(|krate| krate.data(db)).map(|data| (data.origin.is_local(), data.crate_attrs.iter().any(|attribute| attribute == &"#![register_tool(salsa)]".into()))).collect::<Vec<_>>()
    });
    assert!(attributes.iter().all(|(local, has)| local == has), "{attributes:?}");
}
