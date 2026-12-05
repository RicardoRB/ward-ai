//! The control-flow dump of every Java fixture equals the committed golden of the Java
//! `ControlFlowDump`.

use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::flow::JavaControlFlow;

fn flow_of(source: &str) -> String {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).unwrap();
    let tree = JavaFrontend.parse(&unit).tree;
    let result = JavaControlFlow.lower(&unit, &tree);
    assert!(result.failures.is_empty(), "{:?}", result.failures);
    result
        .graphs
        .iter()
        .map(|graph| format!("{}\n", render_control_flow(graph)))
        .collect()
}

#[test]
fn every_fixture_gives_the_java_dump() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-lang-jvm/src/test/resources/cfg/java");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".java"))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let source = fs::read_to_string(folder.join(&name)).unwrap();
        let golden = fs::read_to_string(folder.join(name.replace(".java", ".cfg"))).unwrap();
        assert_eq!(flow_of(&source), golden, "{name}");
    }
}
