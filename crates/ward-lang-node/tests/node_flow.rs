//! The control-flow dump of every TypeScript and JavaScript fixture under
//! `ward-lang-node/src/test/resources/cfg/` equals its committed `.cfg` golden, which the Java
//! `NodeControlFlowGoldenTest` wrote.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::flow::NodeControlFlow;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-lang-node/src/test/resources/cfg")
}

fn dump(name: &str, source: &str) -> String {
    let typescript = name.ends_with(".ts");
    let language = if typescript {
        AnalysisLanguage::TypeScript
    } else {
        AnalysisLanguage::JavaScript
    };
    let unit = SourceUnit::new(format!("src/{name}"), language, source).unwrap();
    let parsed = if typescript {
        TypeScriptFrontend.parse(&unit)
    } else {
        JavaScriptFrontend.parse(&unit)
    };
    assert!(
        parsed.diagnostics.is_empty(),
        "{name}: {:?}",
        parsed.diagnostics
    );
    let result = NodeControlFlow::new().lower(&unit, &parsed.tree);
    assert!(result.failures.is_empty(), "{name}: {:?}", result.failures);
    result
        .graphs
        .iter()
        .map(|graph| format!("{}\n", render_control_flow(graph)))
        .collect()
}

fn sources(language: &str, extension: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(fixtures().join(language))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    found.sort();
    found
}

fn differing(language: &str, extension: &str) -> (usize, Vec<String>) {
    let all = sources(language, extension);
    let mut failed = Vec::new();
    for source in &all {
        let name = source.file_name().unwrap().to_string_lossy().into_owned();
        let golden = fs::read_to_string(source.with_extension("cfg")).unwrap();
        let actual = dump(&name, &fs::read_to_string(source).unwrap());
        if actual != golden {
            failed.push(format!(
                "{name}\n--- expected\n{golden}--- actual\n{actual}"
            ));
        }
    }
    (all.len(), failed)
}

#[test]
fn every_typescript_fixture_gives_the_java_control_flow() {
    let (count, failed) = differing("typescript", "ts");
    assert_eq!(count, 20);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn every_javascript_fixture_gives_the_java_control_flow() {
    let (count, failed) = differing("javascript", "js");
    assert_eq!(count, 20);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn an_exported_function_is_named_after_its_module() {
    let graphs = dump("a.ts", "export function run(): void {\n  go();\n}\n");
    assert!(graphs.contains("graph src/a#run"), "{graphs}");
}

#[test]
fn a_file_of_declarations_only_has_no_module_graph() {
    let graphs = dump("a.ts", "function run(): void {\n  go();\n}\n");
    assert!(graphs.starts_with("graph run\n"), "{graphs}");
    assert!(!graphs.contains("<module>"), "{graphs}");
}

#[test]
fn an_arrow_with_an_expression_body_returns_its_value() {
    let graphs = dump("a.js", "const f = (x) => x || y;\n");
    assert!(graphs.contains("graph f\n"), "{graphs}");
    assert!(graphs.contains("s:call <value-split>(0)"), "{graphs}");
}
