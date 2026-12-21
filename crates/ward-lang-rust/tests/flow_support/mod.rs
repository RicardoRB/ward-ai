//! What the taint tests of Rust sources share: the control-flow graphs of a source text.

use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::flow::RustControlFlow;

/// The graphs of `source`, which must parse without a diagnostic.
pub fn graphs(source: &str) -> Vec<ControlFlowGraph> {
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, source).unwrap();
    let parsed = RustFrontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    RustControlFlow::default().lower(&unit, &parsed.tree).graphs
}
