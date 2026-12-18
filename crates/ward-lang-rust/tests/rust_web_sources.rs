//! A handler parameter that a request fills is a parameter source: an extractor type, a body taken
//! whole in a file that uses axum or actix-web, a text parameter of a rocket route. The specification
//! is written for the test; the shipped one lives in `resources/taint/rust/sources.toml`.

use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, FlowSiteKind, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec, run};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::flow::RustControlFlow;

fn graphs(source: &str) -> Vec<ControlFlowGraph> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).unwrap();
    let parsed = RustFrontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    RustControlFlow::default().lower(&unit, &parsed.tree).graphs
}

fn found(source: &str) -> usize {
    let sources = ["Query", "Path", "HeaderMap", "#body", "#route-parameter"]
        .map(|name| TaintEntry::new(FlowSiteKind::Parameter, name, None, None, vec![]));
    let sink = TaintEntry::new(FlowSiteKind::Call, "sink", None, None, vec![0]);
    run(&graphs(source), &[], &TaintSpec::new(sources.to_vec(), vec![sink], Vec::new(), Vec::new())).len()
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
