//! The two capabilities that the rules on dynamic writes and on function parameters read: the write
//! of a value under a key that is an expression (`a[key] = value`) is a sink site whose argument 0 is
//! the value and argument 1 the key, and a parameter that is not a request carries `#parameter`.
//! The specifications are written for the test; no rule ships them.

use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, FlowSiteKind, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec, run};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::flow::NodeControlFlow;

fn graphs(name: &str, source: &str) -> Vec<ControlFlowGraph> {
    let typescript = name.ends_with(".ts");
    let language = if typescript { AnalysisLanguage::TypeScript } else { AnalysisLanguage::JavaScript };
    let unit = SourceUnit::new(format!("src/{name}"), language, source).unwrap();
    let parsed = if typescript { TypeScriptFrontend.parse(&unit) } else { JavaScriptFrontend.parse(&unit) };
    assert!(parsed.diagnostics.is_empty(), "{name}: {:?}", parsed.diagnostics);
    NodeControlFlow::new().lower(&unit, &parsed.tree).graphs
}

fn entry(kind: FlowSiteKind, name: &str, qualifier: Option<&str>, arguments: Vec<usize>) -> TaintEntry {
    TaintEntry::new(kind, name, None, qualifier.map(str::to_owned), arguments)
}

fn write_spec() -> TaintSpec {
    TaintSpec::new(
        vec![entry(FlowSiteKind::Call, "src", None, vec![])],
        vec![
            entry(FlowSiteKind::MemberWrite, "<dynamic>", Some("=process.env"), vec![0, 1]),
            entry(FlowSiteKind::Call, "sink", None, vec![0]),
        ],
        Vec::new(),
        Vec::new(),
    )
}

fn parameter_spec() -> TaintSpec {
    TaintSpec::new(
        vec![entry(FlowSiteKind::Parameter, "#parameter", None, vec![])],
        vec![entry(FlowSiteKind::Call, "sink", None, vec![0])],
        Vec::new(),
        Vec::new(),
    )
}

fn findings(name: &str, source: &str, spec: &TaintSpec) -> usize {
    run(&graphs(name, source), &[], spec).len()
}

#[test]
fn a_key_from_a_source_reaches_the_dynamic_write_of_the_environment() {
    for name in ["a.js", "a.ts"] {
        assert_eq!(findings(name, "function f() { const key = src(); process.env[key] = 'x'; }", &write_spec()), 1, "{name}");
    }
}

#[test]
fn a_value_from_a_source_reaches_the_dynamic_write_of_the_environment() {
    assert_eq!(findings("a.js", "function f(k) { process.env[k] = src(); }", &write_spec()), 1);
}

#[test]
fn a_dynamic_write_of_fixed_text_under_a_fixed_key_is_clean() {
    assert_eq!(findings("a.js", "function f() { const key = 'HOME'; process.env[key] = 'x'; process.env.PATH = src(); }", &write_spec()), 0);
}

#[test]
fn a_dynamic_write_to_another_object_is_not_the_sink() {
    assert_eq!(findings("a.js", "function f() { const t = {}; t[src()] = 'x'; }", &write_spec()), 0);
}

#[test]
fn a_dynamic_write_is_only_a_sink_and_stores_nothing_into_its_object() {
    let spec = write_spec();
    assert_eq!(findings("a.js", "function f() { const t = {}; t[src()] = 'x'; sink(t); }", &spec), 0);
    assert_eq!(findings("a.js", "function f() { const t = {}; t['k'] = src(); sink(t); }", &spec), 1);
    assert_eq!(findings("a.js", "function f(k) { const t = {}; t[k] = src(); sink(t); }", &spec), 0);
}

#[test]
fn a_parameter_that_is_not_a_request_is_a_source() {
    let spec = parameter_spec();
    assert_eq!(findings("a.js", "function run(sql) { sink(sql); }", &spec), 1);
    assert_eq!(findings("a.ts", "const run = (sql: string, limit = 5) => { sink(sql); };", &spec), 1);
    assert_eq!(findings("a.js", "function run({ sql }) { sink(sql); }", &spec), 1);
}

#[test]
fn a_framework_object_and_an_unused_parameter_are_not_sources() {
    let spec = parameter_spec();
    assert_eq!(findings("a.js", "function handler(req, res, next) { sink(req); sink(res); sink(next); }", &spec), 0);
    assert_eq!(findings("a.js", "function run(sql) { sink('fixed'); }", &spec), 0);
}

#[test]
fn a_helper_that_returns_its_own_parameter_is_not_a_source_for_its_callers() {
    let spec = parameter_spec();
    let helper = "function id(x) { return x.trim(); }\n";
    assert_eq!(findings("a.js", &format!("{helper}function f() {{ sink(id('fixed')); }}"), &spec), 0);
    assert_eq!(findings("a.js", &format!("{helper}function f(v) {{ sink(id(v)); }}"), &spec), 1);
}

#[test]
fn the_key_of_a_dynamic_write_stays_tainted_when_the_lookup_of_a_key_is_a_sanitizer() {
    let mut spec = write_spec();
    spec.sanitizers.push(entry(FlowSiteKind::Call, "<test>", None, vec![]));
    assert_eq!(findings("a.js", "function f() { const key = src(); process.env[key] = 'x'; }", &spec), 1);
}
