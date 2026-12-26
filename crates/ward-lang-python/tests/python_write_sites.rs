//! Writes under a key (`a[key] = value`): a member write whose argument 0 is the value and argument 1
//! the key, only a sink and never a store into its object. The specifications are written for the test.

use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, FlowSiteKind, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec, run};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::flow::PythonControlFlow;

fn graphs(source: &str) -> Vec<ControlFlowGraph> {
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).unwrap();
    PythonControlFlow::default().lower(&unit, &PythonFrontend.parse(&unit).tree).graphs
}

/// A specification written for these tests: `src()` is the source, `os.environ` any write under a
/// key (value 0, key 1) and `sink()` a call.
fn spec(write: &str) -> TaintSpec {
    let entry = |kind, name: &str, qualifier: Option<&str>, arguments| {
        TaintEntry::new(kind, name, None, qualifier.map(str::to_owned), arguments)
    };
    TaintSpec::new(
        vec![entry(FlowSiteKind::Call, "src", None, vec![])],
        vec![
            entry(FlowSiteKind::MemberWrite, write, Some("=os.environ"), vec![0, 1]),
            entry(FlowSiteKind::Call, "sink", None, vec![0]),
        ],
        Vec::new(),
        Vec::new(),
    )
}

fn found(write: &str, body: &str) -> usize {
    run(&graphs(&format!("def f(k):\n    {body}\n")), &[], &spec(write)).len()
}

#[test]
fn a_key_from_a_source_reaches_a_dynamic_write() {
    assert_eq!(found("<dynamic>", "os.environ[src()] = 'x'"), 1);
    assert_eq!(found("<dynamic>", "key = src()\n    os.environ[key] = 'x'"), 1);
}

#[test]
fn a_value_from_a_source_reaches_a_dynamic_write() {
    assert_eq!(found("<dynamic>", "os.environ[k] = src()"), 1);
}

#[test]
fn a_write_under_a_string_key_is_named_after_the_key() {
    assert_eq!(found("PATH", "os.environ['PATH'] = src()"), 1);
    assert_eq!(found("<dynamic>", "os.environ['PATH'] = src()"), 0);
}

#[test]
fn fixed_text_and_other_objects_are_clean() {
    assert_eq!(found("<dynamic>", "os.environ[k] = 'x'"), 0);
    assert_eq!(found("<dynamic>", "table[src()] = 'x'"), 0);
}

#[test]
fn a_write_under_a_key_stores_nothing_into_its_object() {
    let body = "table = {}\n    table[k] = src()\n    sink(table)";
    assert_eq!(run(&graphs(&format!("def f(k):\n    {body}\n")), &[], &spec("<dynamic>")).len(), 0);
}
