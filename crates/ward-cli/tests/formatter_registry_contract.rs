//! Fails the build when an analysis language has no native formatter in the binary. OpenAPI
//! documents are data, and Ward does not format YAML or JSON; Android resources are XML.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::fs;
use std::process::Command;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// An unformatted file of each language that has a formatter; the match fails to compile when a
/// language is added, so it cannot be left out.
fn unformatted(language: AnalysisLanguage) -> Option<(&'static str, &'static str)> {
    match language {
        AnalysisLanguage::Java => Some(("A.java", "class A{int x;}\n")),
        AnalysisLanguage::Kotlin => Some(("A.kt", "class A{val x=1}\n")),
        AnalysisLanguage::TypeScript => Some(("a.ts", "const x={a:1}\n")),
        AnalysisLanguage::JavaScript => Some(("a.js", "const x={a:1}\n")),
        AnalysisLanguage::Python => Some(("a.py", "x=[1,2]\n")),
        AnalysisLanguage::Swift => Some(("a.swift", "let x=[1,2]\n")),
        AnalysisLanguage::Rust => Some(("a.rs", "fn main(){let x=1;}\n")),
        AnalysisLanguage::CSharp => Some(("A.cs", "class A{int x;}\n")),
        AnalysisLanguage::OpenApi | AnalysisLanguage::Android => None,
    }
}

const LANGUAGES: [AnalysisLanguage; 10] = [
    AnalysisLanguage::Java,
    AnalysisLanguage::Kotlin,
    AnalysisLanguage::TypeScript,
    AnalysisLanguage::JavaScript,
    AnalysisLanguage::Python,
    AnalysisLanguage::Swift,
    AnalysisLanguage::Rust,
    AnalysisLanguage::CSharp,
    AnalysisLanguage::OpenApi,
    AnalysisLanguage::Android,
];

#[test]
fn every_analysis_language_but_openapi_and_android_has_a_formatter() {
    let root = std::env::temp_dir().join(format!("ward-formatter-registry-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    fs::create_dir_all(root.join(".git")).expect("create");
    let files: Vec<&str> = LANGUAGES.into_iter().filter_map(unformatted).map(|(file, text)| {
        fs::write(root.join(file), text).expect("write");
        file
    }).collect();
    let output = Command::new(env!("CARGO_BIN_EXE_ward")).args(["format", "--check", "--format", "json"]).current_dir(&root).output().expect("run ward");
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    let listed = report["files"].as_array().expect("files");
    for file in files {
        let entry = listed.iter().find(|entry| entry["path"] == file).unwrap_or_else(|| panic!("{file} has no formatter in the binary: {report}"));
        assert_eq!(entry["status"], "needs-formatting", "{file}: {entry}");
    }
}
