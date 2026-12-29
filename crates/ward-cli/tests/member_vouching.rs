//! A null check that a membership vouches for reads every place that writes to the collection,
//! also in a file that depends on the checked file and that the file does not import: 0.12.x's
//! `RelatedFlows.relatedOf` adds the files around the unit when its graphs or those of its
//! dependencies have such a check. Ward 0.12.4 reports `written` at `src/serve.ts:30:10`, where
//! `register.ts` adds a key from the request, and nothing on `listed`, where it adds a constant.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_cli::application::analysis::DependencyAdapters;
use ward_cli::infrastructure::analysis::{NodeDependencyAdapters, bundled_toolkit};

const RULE: &str = "ward:typescript/path-traversal";

fn project(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/member-vouching").join(name)
}

fn findings(name: &str) -> Vec<String> {
    let root = project(name);
    let units: Vec<SourceUnit> = ["src/register.ts", "src/serve.ts"]
        .iter()
        .map(|path| {
            let text = fs::read_to_string(root.join(path)).expect("fixture source");
            SourceUnit::new(*path, AnalysisLanguage::TypeScript, &text).expect("unit")
        })
        .collect();
    let toolkit = bundled_toolkit();
    let rules: Vec<_> = toolkit.catalog.iter().filter(|rule| rule.id() == RULE).cloned().collect();
    assert_eq!(rules.len(), 1, "the rule is in the catalog");
    let dependencies = NodeDependencyAdapters::default().for_project(&root, &units);
    let result = toolkit.engine.clone().with_dependencies(dependencies).run(&units, &toolkit.frontends, &rules);
    result
        .findings()
        .iter()
        .map(|f| format!("{}:{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect()
}

#[test]
fn a_request_key_written_by_a_dependent_file_keeps_the_finding() {
    assert_eq!(findings("written"), ["src/serve.ts:30:10"]);
}

#[test]
fn a_constant_key_written_by_a_dependent_file_lets_the_membership_vouch() {
    assert!(findings("listed").is_empty());
}
