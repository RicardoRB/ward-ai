//! Every implemented Rust rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/rust/<rule>/`) and reports exactly the positions of
//! `expected.txt`. A rule whose check is not registered yet is counted as pending, not failed; the
//! summary names the families, so a check that lands moves its rules from pending to passing.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

use super::common::{engine, repository, rules};
use crate::rule_fixtures_project::{ProjectFixtures, project_supports};
use crate::rule_fixtures_sweep::{assert_no_failures, sweep};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_rust::application::checks::rust_providers;

/// The path the unit of `file` has: the first line of `filename-<stem>.txt`, else of `filename.txt`, beside it, so a
/// rule that reads the path of a file, such as one about `mod.rs`, gets a fixture; else the name of the file. This is
/// the convention of `ward-parity`.
fn unit_path(file: &Path) -> String {
    let stem = file.file_stem().expect("stem").to_string_lossy().into_owned();
    let directory = file.parent().expect("directory");
    [format!("filename-{stem}.txt"), "filename.txt".to_owned()]
        .iter()
        .find_map(|name| fs::read_to_string(directory.join(name)).ok())
        .map_or_else(
            || file.file_name().expect("name").to_string_lossy().into_owned(),
            |text| text.lines().next().unwrap_or_default().trim().to_owned(),
        )
}

#[test]
fn every_implemented_rust_rule_matches_its_fixtures() {
    let registry = CheckRegistry::new(rust_providers()).expect("registry");
    let known = registry.names().iter().map(|name| (*name).to_owned()).collect();
    // The files of the fixture are the project, as a check of a real project gives it.
    let runner = ProjectFixtures {
        engine: engine(registry),
        known,
        language: AnalysisLanguage::Rust,
        extension: ["rs"],
        rules: rules(),
        repository: repository(),
        dependencies: Vec::new(),
        unit_path,
        scoped: project_supports,
    };
    assert_no_failures(&sweep(&runner));
}
