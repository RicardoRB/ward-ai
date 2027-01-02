//! The Swift syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::swift::SwiftFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn fixtures(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources").join(folder)
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.swift", AnalysisLanguage::Swift, text).unwrap()
}

/// The fixtures of `folder` whose tree differs from its golden in `tests/golden/<folder>`.
fn differing(folder: &str, count: usize) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(fixtures(folder))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), count);
    let mut failed = Vec::new();
    for name in names {
        let text = fs::read_to_string(fixtures(folder).join(&name)).unwrap();
        let parsed = SwiftFrontend.parse(&unit(&text));
        let mut actual = String::new();
        dump(&parsed.tree, 0, &mut actual);
        let golden =
            fs::read_to_string(root().join("golden").join(folder).join(format!("{name}.tree")))
                .unwrap();
        if actual != golden {
            let line = actual.lines().zip(golden.lines()).position(|(a, b)| a != b);
            failed.push(format!("{name} {:?} at line {line:?}", parsed.diagnostics.first().map(|d| (d.line(), d.column()))));
        }
    }
    failed
}

#[test]
fn every_syntax_fixture_gives_the_swift_tree() {
    let failed = differing("swift", 62);
    assert!(failed.is_empty(), "{} differ:\n{}", failed.len(), failed.join("\n"));
}

/// One fixture per decision the parser takes by lookahead or backtracking where ANTLR predicts:
/// generic arguments or `<`, a function result, a call on the same line, the statement
/// alternatives of `SwiftQuickPrediction`, the precedence of a left-recursive rule, and the
/// choices only a longer lookahead settles.
#[test]
fn every_prediction_fixture_gives_the_swift_tree() {
    let failed = differing("swift-prediction", 6);
    assert!(failed.is_empty(), "{} differ:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn a_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let parsed = SwiftFrontend.parse(&unit("func f( {\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].rule_id(), "syntax");
    assert!(parsed.tree.children.is_empty());
}
