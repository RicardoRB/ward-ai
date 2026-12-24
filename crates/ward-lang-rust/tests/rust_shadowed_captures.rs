//! A closure that names a variable as the one it captures reads the outer variable, not itself:
//! following the writes of its variables ends.

mod flow_support;

use ward_analysis_api::domain::ir::FlowSiteKind;
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec, run};
use flow_support::graphs;

fn entry(name: &str, arguments: Vec<usize>) -> TaintEntry {
    TaintEntry::new(FlowSiteKind::Call, name, None, None, arguments)
}

/// The findings in a closure of `body`, which ends by passing a source to a sink.
fn found(body: &str) -> usize {
    let spec = TaintSpec::new(vec![entry("src", vec![])], vec![entry("sink", vec![0])], Vec::new(), Vec::new());
    let code = format!("fn f(x: Option<u8>, y: Option<u8>) {{\nlet g = move || {{\n{body}\n}};\n}}\n");
    run(&graphs(&code), &[], &spec).len()
}

/// The analysis of `body` ends, with the findings of a closure that names no variable twice.
fn ends(body: &str) {
    assert_eq!(found(body), found("let z = &x;\nlet n = z?;\nsink(src());\nSome(n)"), "{body}");
}

#[test]
fn a_variable_named_as_the_captured_one_it_reads_ends_the_analysis() {
    ends("let x = &x;\nlet n = x?;\nsink(src());\nSome(n)");
    ends("let x = x.as_ref();\nlet n = x?;\nsink(src());\nSome(n)");
    ends("let x = x.and_then(|v| x);\nsink(src());\nreturn x;");
}

#[test]
fn variables_named_as_each_others_captured_ones_end_the_analysis() {
    ends("let y = x;\nlet x = y;\nsink(src());\nreturn x;");
    ends("let z = x;\nlet x = y;\nlet y = z;\nsink(src());\nreturn y;");
}
