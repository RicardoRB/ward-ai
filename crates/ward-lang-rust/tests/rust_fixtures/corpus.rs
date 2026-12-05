//! The Rust rules of the `strict` preset and every Rust security rule over the pinned ripgrep and tokio sources, as
//! `RustCorpusSmokeTest` runs them in 0.12.x. The extracted archives are read from `target/rust-corpus/` (link the
//! `rust` folder that `fetch-corpora.sh` fills there); the findings are written to `target/rust-corpus-findings.txt` in
//! the form of the Java run's `rust-corpus-findings.txt`, so the two files can be compared with `diff`. Skipped when
//! the folder is absent. The count of each rule must equal the committed `rust-corpus-report.txt`.
use crate::common::{engine, repository, rules};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::RulePreset;
use ward_lang_rust::application::checks::rust_providers;

/// The report name and the archive folder of each corpus, in report order.
const CORPORA: [(&str, &str); 2] = [("ripgrep", "ripgrep-15.2.0"), ("tokio", "tokio-tokio-1.54.1")];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

fn units(root: &Path) -> Vec<SourceUnit> {
    CORPORA
        .iter()
        .flat_map(|(name, folder)| {
            let base = root.join(folder);
            let mut files = Vec::new();
            sources(&base, &mut files);
            files.sort();
            files.into_iter().map(move |file| {
                let relative = file.strip_prefix(&base).expect("below the corpus").to_string_lossy().replace('\\', "/");
                let text = fs::read_to_string(&file).expect("utf-8 source");
                SourceUnit::new(format!("{name}/{relative}"), AnalysisLanguage::Rust, text).expect("a unit")
            })
        })
        .collect()
}

#[test]
fn writes_the_findings_of_the_pinned_corpora() {
    let target = repository().join("target");
    let root = target.join("rust-corpus");
    if !root.is_dir() {
        return;
    }
    let mut selected: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.covers(AnalysisLanguage::Rust))
        .filter(|rule| RulePreset::Strict.selects_listed(rule.presets(), "") || rule.category() == "security")
        .collect();
    selected.sort_by(|a, b| a.id().cmp(b.id()));
    let (engine, frontends) = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let result = engine.run(&units(&root), &frontends, &selected);
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    let mut lines: Vec<String> = result
        .findings()
        .iter()
        .map(|f| format!("{} | {}:{} | {}", f.rule_id(), f.file().unwrap_or("null"), f.line().map_or("null".to_owned(), |l| l.to_string()), f.message()))
        .collect();
    lines.sort();
    lines.dedup();
    let mut text = String::new();
    for line in &lines {
        let _ = writeln!(text, "{line}");
    }
    fs::write(target.join("rust-corpus-findings.txt"), text).expect("written");
    println!("rules {} | findings {}", selected.len(), lines.len());
    let mut counted: BTreeMap<String, usize> = selected.iter().map(|rule| (rule.id().to_owned(), 0)).collect();
    for line in &lines {
        let rule = line.split(" | ").next().unwrap_or_default();
        *counted.entry(rule.to_owned()).or_default() += 1;
    }
    assert_eq!(counted, reported(), "the counts of rust-corpus-report.txt");
}

/// The findings of each rule in the committed report of the Java run.
fn reported() -> BTreeMap<String, usize> {
    let report = repository().join("ward-cli/src/test/resources/benchmark/rust-corpus-report.txt");
    fs::read_to_string(report)
        .expect("report")
        .lines()
        .filter(|line| line.starts_with("ward:"))
        .map(|line| {
            let fields: Vec<&str> = line.split(" | ").collect();
            let count = fields[1].trim_start_matches("findings ").parse().expect("a count");
            (fields[0].to_owned(), count)
        })
        .collect()
}
