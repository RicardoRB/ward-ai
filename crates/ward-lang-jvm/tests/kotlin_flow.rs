//! The control-flow dump of every Kotlin fixture equals the committed golden of the Kotlin
//! lowering of 0.12.x.

mod golden_dump;

use golden_dump::every_fixture_gives_its_golden;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::flow::KotlinControlFlow;

fn flow_of(source: &str) -> String {
    let unit = SourceUnit::new("A.kt", AnalysisLanguage::Kotlin, source).unwrap();
    let parsed = KotlinFrontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let result = KotlinControlFlow.lower(&unit, &parsed.tree);
    assert!(result.failures.is_empty(), "{:?}", result.failures);
    result
        .graphs
        .iter()
        .map(|graph| format!("{}\n", render_control_flow(graph)))
        .collect()
}

#[test]
fn every_fixture_gives_the_kotlin_dump() {
    every_fixture_gives_its_golden("lang-jvm/cfg/kotlin", ".kt", ".cfg", flow_of);
}
