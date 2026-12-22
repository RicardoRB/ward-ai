//! Findings that lie in Rust test code are marked as test code, so a report gives them the `test` scope
//! whatever the rule and the path (#1349); findings of production code next to them are not.
use super::common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{CheckRegistry, RuleEngine};
use ward_lang_rust::application::checks::rust_providers;

const RULE: &str = "needless-return";
const RETURNING: &str = "fn f() -> u8 { return 1; }\n";

/// The `(line, is_test_code)` of each finding of `RULE` over `files`, each given as a path and a source.
fn marks(files: &[(&str, &str)]) -> Vec<(String, usize, bool)> {
    let engine = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let units: Vec<SourceUnit> =
        files.iter().map(|(path, source)| SourceUnit::new(*path, AnalysisLanguage::Rust, *source).expect("unit")).collect();
    let limit = std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial());
    let frontends: Vec<_> = engine.1.iter().map(|support| support.for_units(&units, &Default::default(), &limit)).collect();
    let definition: Vec<_> = rules().into_iter().filter(|r| r.id() == format!("ward:rust/{RULE}")).collect();
    assert_eq!(definition.len(), 1, "{RULE} is a bundled rule");
    let result = engine.0.run(&units, &frontends, &definition);
    let mut found: Vec<_> = result
        .findings()
        .iter()
        .map(|finding| (finding.file().unwrap_or_default().to_owned(), finding.line().unwrap_or(0), finding.is_test_code()))
        .collect();
    found.sort();
    found
}

/// How many findings of `rule` a project of `files` keeps after the declarations across files are applied.
fn project(rule: &str, files: &[(&str, &str)]) -> usize {
    let engine = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let units: Vec<SourceUnit> =
        files.iter().map(|(path, source)| SourceUnit::new(*path, AnalysisLanguage::Rust, *source).expect("unit")).collect();
    let frontends: Vec<_> = engine.1.iter().map(|support| support.for_units(&units, &Default::default(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect();
    let definition: Vec<_> = rules().into_iter().filter(|r| r.id() == format!("ward:rust/{rule}")).collect();
    let result = engine.0.run(&units, &frontends, &definition);
    RuleEngine::without_declared(result.findings().to_vec(), &units, &frontends).len()
}

fn in_one_file(source: &str) -> Vec<(usize, bool)> {
    marks(&[("src/lib.rs", source)]).into_iter().map(|(_, line, test)| (line, test)).collect()
}

#[test]
fn a_finding_in_a_cfg_test_module_is_test_code_and_one_in_production_code_is_not() {
    let source = format!("{RETURNING}#[cfg(test)]\nmod checks {{\n    fn g() -> u8 {{ return 2; }}\n}}\n");
    assert_eq!(in_one_file(&source), [(1, false), (4, true)]);
}

#[test]
fn a_finding_in_a_test_function_is_test_code() {
    let source = format!("{RETURNING}#[test]\nfn g() -> u8 {{ return 2; }}\n#[tokio::test]\nasync fn h() -> u8 {{ return 3; }}\n");
    assert_eq!(in_one_file(&source), [(1, false), (3, true), (5, true)]);
}

#[test]
fn a_finding_under_cfg_all_with_a_test_term_is_test_code() {
    let source = "#[cfg(all(test, feature = \"x\"))]\nfn g() -> u8 { return 2; }\n#[cfg(not(test))]\nfn h() -> u8 { return 3; }\n";
    assert_eq!(in_one_file(source), [(2, true), (4, false)]);
}

#[test]
fn a_finding_in_a_module_named_tests_gated_by_any_is_test_code() {
    let source = "#[cfg(any(test, fuzzing))]\nmod tests {\n    fn g() -> u8 { return 2; }\n}\n";
    assert_eq!(in_one_file(source), [(3, true)]);
}

#[test]
fn every_finding_of_a_test_file_an_example_a_benchmark_or_a_build_script_is_test_code() {
    for path in ["src/tests.rs", "tests/it.rs", "crates/x/examples/run.rs", "crates/x/benches/b.rs", "build.rs"] {
        let found = marks(&[(path, RETURNING)]);
        assert_eq!(found, [(path.to_owned(), 1, true)], "{path}");
    }
    assert_eq!(marks(&[("src/lib.rs", RETURNING)]), [("src/lib.rs".to_owned(), 1, false)]);
}

#[test]
fn every_finding_of_a_file_that_a_cfg_test_module_declares_is_test_code() {
    let found = marks(&[("src/lib.rs", "#[cfg(test)]\nmod support;\nmod real;\n"), ("src/support.rs", RETURNING), ("src/real.rs", RETURNING)]);
    assert_eq!(found, [("src/real.rs".to_owned(), 1, false), ("src/support.rs".to_owned(), 1, true)]);
}

#[test]
fn a_finding_in_a_file_or_module_that_starts_with_cfg_test_is_test_code() {
    assert_eq!(in_one_file(&format!("#![cfg(test)]\n{RETURNING}")), [(2, true)]);
    assert_eq!(in_one_file(&format!("#![cfg(all(test, unix))]\n{RETURNING}")), [(2, true)]);
    assert_eq!(in_one_file(&format!("#![cfg(not(test))]\n{RETURNING}")), [(2, false)]);
    assert_eq!(in_one_file(&format!("#![cfg(any(test, feature = \"x\"))]\n{RETURNING}")), [(2, false)]);
}

const TESTY: &str = "pub fn week(x: Option<u64>) -> u64 {\n    println!(\"w\");\n    x.unwrap() * 86400\n}\n";

#[test]
fn the_rules_that_leave_tests_out_leave_out_a_file_that_is_test_code() {
    let ids = ["unwrap-used", "print-stdout", "magic-number"];
    let test_files: [&[(&str, &str)]; 3] = [
        &[("src/parts/mod.rs", "#[cfg(test)]\nmod helpers;\n"), ("src/parts/helpers.rs", TESTY)],
        &[("src/lib.rs", "#[cfg(all(test, unix))]\nmod helpers;\n"), ("src/helpers.rs", TESTY)],
        &[("src/lib.rs", "mod support;\n"), ("src/support.rs", "#![cfg(test)]\nmod deeper;\n"), ("src/support/deeper.rs", TESTY)],
    ];
    for rule in ids {
        for files in test_files {
            assert_eq!(project(rule, files), 0, "{rule} {files:?}");
        }
        assert_eq!(project(rule, &[("src/lib.rs", "mod helpers;\n"), ("src/helpers.rs", TESTY)]), 1, "{rule}");
    }
}
