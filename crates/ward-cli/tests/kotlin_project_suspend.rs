//! `redundant-suspend-modifier` reads the `suspend` of a member that another file of the project
//! declares: the call may suspend, so the function keeps its modifier. A receiver whose type no
//! file declares is unknown, so the rule reports it as low only (#1030); a plain member of a project type still
//! leaves the modifier redundant.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_cli::application::analysis::TypeFactsAdapters;
use ward_cli::infrastructure::analysis::{JvmTypeFactsAdapters, bundled_toolkit};

const RULE: &str = "ward:kotlin/redundant-suspend-modifier";

fn project(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/kotlin-suspend").join(name)
}

fn sources(directory: &Path, prefix: &str, units: &mut Vec<SourceUnit>) {
    let mut entries: Vec<_> = fs::read_dir(directory).expect("fixture").flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            sources(&entry.path(), &format!("{name}/"), units);
        } else {
            let text = fs::read_to_string(entry.path()).expect("fixture source");
            units.push(SourceUnit::new(&name, AnalysisLanguage::Kotlin, &text).expect("unit"));
        }
    }
}

fn findings(name: &str) -> Vec<String> {
    let mut units = Vec::new();
    sources(&project(name), "", &mut units);
    let toolkit = bundled_toolkit();
    let rules: Vec<_> = toolkit.catalog.iter().filter(|rule| rule.id() == RULE).cloned().collect();
    assert_eq!(rules.len(), 1, "the rule is in the catalog");
    let typed = JvmTypeFactsAdapters::default().for_project(&project(name));
    let frontends: Vec<_> = toolkit
        .frontends
        .iter()
        .map(|support| match typed.iter().find(|(language, _)| *language == support.language()) {
            Some((_, facts)) => support.clone().with_type_facts(facts.clone()).for_units(&units, &BTreeMap::new(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial())),
            None => support.clone(),
        })
        .collect();
    let result = toolkit.engine.clone().run(&units, &frontends, &rules);
    result
        .findings()
        .iter()
        .filter(|f| f.certainty() == Certainty::High)
        .map(|f| format!("{}:{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0)))
        .collect()
}

#[test]
fn a_suspend_member_of_a_type_in_another_file_keeps_the_modifier() {
    assert!(findings("cross-file").is_empty());
}

#[test]
fn a_receiver_of_an_unknown_type_keeps_the_modifier() {
    assert!(findings("unknown-receiver").is_empty());
}

#[test]
fn a_plain_member_of_a_project_type_leaves_the_modifier_redundant() {
    assert_eq!(findings("plain-member"), ["A.kt:6:5"]);
}
