//! Every implemented Python rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/python/<rule>/`) and reports exactly the positions of
//! `expected.txt`. A rule whose check is not registered yet is counted as pending, not failed; the
//! summary names the families, so a check that lands moves its rules from pending to passing.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

use super::common::{dependencies, engine, repository, rules};
use crate::rule_fixtures_project::{ProjectFixtures, project_supports};
use crate::rule_fixtures_sweep::{assert_no_failures, sweep};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{CheckRegistry, FrontendSupport};
use ward_lang_python::application::checks::python_providers;

/// The path the file is analysed under: the line of `path-<stem>.txt` beside it for a rule that
/// reads the path of a file, else its own name.
fn unit_path(file: &Path) -> String {
    let stem = file.file_stem().expect("stem").to_string_lossy().into_owned();
    fs::read_to_string(file.with_file_name(format!("path-{stem}.txt")))
        .map(|text| text.trim().to_owned())
        .unwrap_or_else(|_| file.file_name().expect("name").to_string_lossy().into_owned())
}

/// A fixture with a peer file is a project: the frontends learn what the files declare.
fn scoped(supports: &[FrontendSupport], units: &[SourceUnit]) -> Vec<FrontendSupport> {
    if units.len() > 1 { project_supports(supports, units) } else { supports.to_vec() }
}

#[test]
fn every_implemented_python_rule_matches_its_fixtures() {
    let registry = CheckRegistry::new(python_providers()).expect("registry");
    let known = registry.names().iter().map(|name| (*name).to_owned()).collect();
    let runner = ProjectFixtures {
        engine: engine(registry),
        known,
        language: AnalysisLanguage::Python,
        extension: ["py"],
        rules: rules(),
        repository: repository(),
        dependencies: dependencies(),
        unit_path,
        scoped,
    };
    assert_no_failures(&sweep(&runner));
}
