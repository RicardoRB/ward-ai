//! The control-flow dump of every TypeScript and JavaScript fixture under
//! `ward-lang-node/src/test/resources/cfg/` equals its committed `.cfg` golden, which the Java
//! `NodeControlFlowGoldenTest` wrote.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_engine::application::rule::{BuiltCheck, RuleBody, RuleFile};
use ward_analysis_engine::domain::check::{FlowView, UnitViews};
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::application::checks::unsafe_value_factory;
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

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The positions the `node-unsafe-value` check of `rule` reports on a fixture, given the graphs
/// of the lowering, as the engine would give them once it runs `DATAFLOW` and `TAINT` rules.
fn unsafe_value_positions(body: &str, file: &Path) -> Vec<String> {
    let parsed_body = RuleBody::parse(body).unwrap();
    let Ok(BuiltCheck::Unit(check)) = unsafe_value_factory().create(&parsed_body) else {
        panic!("node-unsafe-value builds a unit check");
    };
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    let typescript = name.ends_with(".ts");
    let language = if typescript {
        AnalysisLanguage::TypeScript
    } else {
        AnalysisLanguage::JavaScript
    };
    let unit = SourceUnit::new(name.clone(), language, fs::read_to_string(file).unwrap()).unwrap();
    let parsed = if typescript {
        TypeScriptFrontend.parse(&unit)
    } else {
        JavaScriptFrontend.parse(&unit)
    };
    let graphs = NodeControlFlow::new().lower(&unit, &parsed.tree).graphs;
    let views = UnitViews {
        scopes: None,
        flow: Some(FlowView { graphs, related: std::sync::Arc::default() }),
    };
    check
        .matches_viewed(&parsed.tree, &unit, &views)
        .iter()
        .filter_map(|found| found.span)
        .map(|span| format!("{}:{}", span.start_line(), span.start_column()))
        .collect()
}

#[test]
/// The violating fixtures only: the passing ones need the Java `NodeProgramData`, which is not
/// ported, so the check is not registered (see `unsafe_value_factory`).
fn every_unsafe_value_rule_reports_its_violating_fixture_given_the_graphs() {
    let file =
        repository().join("ward-lang-node/src/main/resources/rules/node/security-config.toml");
    let rules =
        RuleFile::read("security-config.toml", &fs::read_to_string(&file).unwrap()).unwrap();
    let mut failed = Vec::new();
    let mut run = 0;
    for rule in rules
        .iter()
        .filter(|rule| rule.body().contains("node-unsafe-value"))
    {
        let (language, name) = rule
            .id()
            .trim_start_matches("ward:")
            .split_once('/')
            .unwrap();
        let extension = if language == "typescript" { "ts" } else { "js" };
        let directory = repository()
            .join("ward-cli/src/test/resources/rules")
            .join(language)
            .join(name);
        let expected: Vec<String> = fs::read_to_string(directory.join("expected.txt"))
            .unwrap()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect();
        let violating = unsafe_value_positions(
            rule.body(),
            &directory.join(format!("violating.{extension}")),
        );
        if violating != expected {
            failed.push(format!(
                "{}: violating {violating:?} != {expected:?}",
                rule.id()
            ));
        }
        run += 1;
    }
    assert_eq!(run, 6);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
