//! A handler parameter that a request fills is a parameter source: an extractor type, a body taken
//! whole in a file that uses axum or actix-web, a text parameter of a rocket route. The specification
//! is written for the test; the shipped one lives in `resources/taint/rust/sources.toml`.

mod flow_support;

use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, FlowSiteKind, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ProjectContext, WorkLimit};
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec, run};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::flow::RustControlFlow;
use flow_support::graphs;
use std::sync::Arc;

fn found(source: &str) -> usize {
    reached(&graphs(source))
}

fn reached(graphs: &[ControlFlowGraph]) -> usize {
    let sources = ["Query", "Path", "HeaderMap", "#body", "#route-parameter"]
        .map(|name| TaintEntry::new(FlowSiteKind::Parameter, name, None, None, vec![]));
    let sink = TaintEntry::new(FlowSiteKind::Call, "sink", None, None, vec![0]);
    run(graphs, &[], &TaintSpec::new(sources.to_vec(), vec![sink], Vec::new(), Vec::new())).len()
}

#[test]
fn an_extractor_binding_and_its_fields_are_tainted() {
    assert_eq!(found("async fn h(Query(q): Query<Q>) { sink(q.name); }"), 1);
    assert_eq!(found("async fn h(q: web::Query<Q>) { sink(q.name.clone()); }"), 1);
    assert_eq!(found("async fn h(headers: HeaderMap) { sink(headers.get(\"x\")); }"), 1);
}

#[test]
fn the_path_type_of_std_is_no_extractor() {
    assert_eq!(found("fn h(p: &Path) { sink(p); }"), 0);
    assert_eq!(found("fn h(p: &std::path::Path) { sink(p); }"), 0);
}

#[test]
fn an_extractor_parsed_into_numbers_is_no_input() {
    assert_eq!(found("async fn h(Path(id): Path<u32>) { sink(id); }"), 0);
    assert_eq!(found("async fn h(Path((a, b)): Path<(u32, i64)>) { sink(a); }"), 0);
    assert_eq!(found("async fn h(Path(name): Path<String>) { sink(name); }"), 1);
    assert_eq!(found("async fn h(Path((a, b)): Path<(u32, String)>) { sink(b); }"), 1);
}

#[test]
fn a_text_body_is_input_only_of_an_async_handler_in_a_web_file() {
    assert_eq!(found("use axum::Router;\nasync fn h(body: String) { sink(body); }"), 1);
    assert_eq!(found("use actix_web::web;\nasync fn h(body: Bytes) { sink(body); }"), 1);
    assert_eq!(found("use axum::Router;\nfn h(body: String) { sink(body); }"), 0);
    assert_eq!(found("async fn h(body: String) { sink(body); }"), 0);
}

#[test]
fn a_text_parameter_of_a_rocket_route_with_a_named_path_is_input() {
    assert_eq!(found("#[get(\"/hi/<name>\")]\nfn h(name: &str) { sink(name); }"), 1);
    assert_eq!(found("#[get(\"/hi\")]\nfn h(name: &str) { sink(name); }"), 0);
    assert_eq!(found("fn h(name: &str) { sink(name); }"), 0);
}

/// The graphs of `source` as a file of a project that holds these manifests, by path.
fn graphs_in_project(manifests: &[(&str, &str)], source: &str) -> Vec<ControlFlowGraph> {
    let unit = SourceUnit::new("src/m.rs", AnalysisLanguage::Rust, source).unwrap();
    let parsed = RustFrontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let files = manifests.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    let project = ProjectContext::new(Vec::new(), files, Arc::new(RustFrontend), Arc::new(WorkLimit::new(1).unwrap()));
    RustControlFlow::default().for_project(&project).unwrap().lower(&unit, &parsed.tree).graphs
}

/// #1406: a crate of the project can re-export an extractor, so its names stay one; another crate that is no web
/// framework does not. A crate of the project is named by its package, its library, or the folder or renamed web
/// crate that a dependency gives a name.
#[test]
fn a_generic_type_of_a_crate_of_the_project_stays_an_extractor() {
    let manifest = "[package]\nname = \"shop\"\n[lib]\nname = \"shop_lib\"\n\n[dependencies]\nshared = { path = \"../shared\" }\nhttp_kit = { package = \"axum\", version = \"0.8\" }\nsome_ecs = \"1\"\n";
    let member = "[package]\nname = \"web-types\"\n";
    let files = [("Cargo.toml", manifest), ("web-types/Cargo.toml", member)];
    let taken = |from: &str| reached(&graphs_in_project(&files, &format!("use {from}::Query;\nfn h(q: Query<Login>) {{ sink(q); }}")));
    for own in ["shop", "shop_lib", "shared", "web_types", "http_kit", "crate::extract", "axum::extract"] {
        assert_eq!(taken(own), 1, "{own}");
    }
    assert_eq!(taken("some_ecs::system"), 0);
}
