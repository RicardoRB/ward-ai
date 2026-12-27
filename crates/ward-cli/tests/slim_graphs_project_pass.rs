//! #1406: the project-wide pass of the taint rules reads slim graphs. Every taint rule of every
//! language runs here on its fixtures with the dependencies of the gate, so that the engine's
//! verify mode computes the pass over the slim graphs and over the full ones and fails, naming the
//! rule, when they differ. The fixture tests of the language crates link no files, so they never
//! run that pass, except for Python.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_cli::infrastructure::analysis::bundled_toolkit;

const LANGUAGES: [(AnalysisLanguage, &str); 8] = [
    (AnalysisLanguage::Java, "java"),
    (AnalysisLanguage::Kotlin, "kotlin"),
    (AnalysisLanguage::Python, "python"),
    (AnalysisLanguage::TypeScript, "typescript"),
    (AnalysisLanguage::JavaScript, "javascript"),
    (AnalysisLanguage::Swift, "swift"),
    (AnalysisLanguage::CSharp, "csharp"),
    (AnalysisLanguage::Rust, "rust"),
];

/// The sources of the fixture folder `dir`: its files that are not expectations.
fn sources(dir: &Path, language: AnalysisLanguage) -> Vec<SourceUnit> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir).expect("fixtures").map(|entry| entry.expect("entry").path()).collect();
    files.sort();
    files
        .iter()
        .filter(|file| file.is_file() && !file.extension().is_some_and(|extension| extension == "txt" || extension == "json"))
        .map(|file| {
            let name = file.file_name().expect("name").to_string_lossy();
            SourceUnit::new(name.as_ref(), language, fs::read_to_string(file).expect("source")).expect("unit")
        })
        .collect()
}

/// Runs the taint `rule` over the fixtures in `dir`; how many findings it gave.
fn run(rule: &RuleDefinition, dir: &Path, language: AnalysisLanguage) -> usize {
    let toolkit = bundled_toolkit();
    let units = sources(dir, language);
    let dependencies = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(dir, &units)).collect();
    let engine = toolkit.engine.clone().with_dependencies(dependencies);
    engine.run(&units, &toolkit.frontends, std::slice::from_ref(rule)).findings().len()
}

#[test]
fn the_project_pass_gives_over_slim_graphs_what_it_gives_over_full_ones_for_every_taint_fixture() {
    let rules = bundled_toolkit().catalog;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("testdata").join("rules");
    for (language, folder) in LANGUAGES {
        let (mut checked, mut found) = (0, 0);
        for rule in rules.iter().filter(|rule| rule.capability() == RuleCapability::Taint && rule.languages().contains(&language)) {
            let dir = fixtures.join(folder).join(rule.id().rsplit('/').next().expect("name"));
            if dir.is_dir() {
                checked += 1;
                found += run(rule, &dir, language);
            }
        }
        // A language whose injection rules read one file only has no taint rule and no project pass.
        let linked = !matches!(language, AnalysisLanguage::Swift | AnalysisLanguage::Rust);
        assert!((checked > 0 || !linked) && (found > 0 || checked == 0), "{folder}: {checked} taint rules ran on their fixtures and found {found} flows");
        println!("language={folder} taint_rules={checked} findings={found}");
    }
}
