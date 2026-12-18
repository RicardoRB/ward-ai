//! A macro call is a call site named with its `!`, so a taint specification can name a macro as a
//! sink: `warn!` of `log::warn!`, with its qualifier, and the arguments of the macro by position. The
//! specifications are written for the test; no rule ships them.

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

fn entry(name: &str, qualifier: Option<&str>, arguments: Vec<usize>) -> TaintEntry {
    TaintEntry::new(FlowSiteKind::Call, name, None, qualifier.map(str::to_owned), arguments)
}

/// `src()` is the source; the sinks are the macro `sink!` and the macro `warn!` of `log`.
fn spec(arguments: Vec<usize>) -> TaintSpec {
    TaintSpec::new(
        vec![entry("src", None, vec![])],
        vec![entry("sink!", None, arguments.clone()), entry("warn!", Some("=log"), arguments)],
        vec![entry("clean", None, vec![])],
        Vec::new(),
    )
}

fn found(body: &str, arguments: Vec<usize>) -> usize {
    run(&graphs(&format!("fn f() {{\n{body}\n}}\n")), &[], &spec(arguments)).len()
}

#[test]
fn a_tainted_argument_of_a_macro_the_tokens_of_which_are_not_parsed_is_found() {
    assert_eq!(found("let a = src();\nsink!(\"user {}\", a);", vec![1]), 1);
    assert_eq!(found("let a = src();\nsink!(\"user {}\", a, 3);", vec![1]), 1);
    assert_eq!(found("let a = src();\nsink!(\"user {}\", other(a));", vec![1]), 1);
    assert_eq!(found("let a = src();\nsink!(name = %a, \"user\");", vec![0]), 1);
}

#[test]
fn the_position_of_an_argument_is_the_one_between_the_top_level_commas() {
    assert_eq!(found("let a = src();\nsink!(\"user {}\", a);", vec![0]), 0);
    assert_eq!(found("let a = src();\nsink!(\"fixed\", (a, 1));", vec![1]), 1);
    assert_eq!(found("let a = src();\nsink!(\"fixed\", [a, 1], 2);", vec![2]), 0);
}

#[test]
fn a_value_captured_by_the_format_string_is_found() {
    assert_eq!(found("let a = src();\nsink!(\"user {a}\");", vec![0]), 1);
}

#[test]
fn a_clean_argument_and_a_sanitized_one_are_not_found() {
    assert_eq!(found("let a = clean(src());\nsink!(\"user {}\", a);", vec![1]), 0);
    assert_eq!(found("let a = 1;\nsink!(\"user {}\", a);", vec![1]), 0);
}

#[test]
fn a_macro_is_named_with_its_path_for_the_qualifier() {
    assert_eq!(found("let a = src();\nlog::warn!(\"user {}\", a);", vec![1]), 1);
    assert_eq!(found("let a = src();\nother::warn!(\"user {}\", a);", vec![1]), 0);
}

#[test]
fn a_function_is_not_the_macro_of_its_name() {
    assert_eq!(found("let a = src();\nsink(a);", vec![0]), 0);
}

#[test]
fn a_tainted_value_through_format_reaches_the_macro() {
    assert_eq!(found("let a = src();\nlet line = format!(\"u {}\", a);\nsink!(\"{}\", line);", vec![1]), 1);
}
