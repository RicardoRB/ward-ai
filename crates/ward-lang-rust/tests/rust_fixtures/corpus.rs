//! The Rust rules of the `strict` preset and every Rust security rule over the pinned ripgrep, tokio, fd and zoxide sources, as
//! `RustCorpusSmokeTest` runs them in 0.12.x. The extracted archives are read from `target/corpus/out/rust`, which
//! `fetch-corpora.sh` fills; the findings are written to `target/rust-corpus-findings.txt` in the form of the Java
//! run's `rust-corpus-findings.txt`, so the two files can be compared with `diff`. Skipped unless `WARD_CORPUS_RUST`
//! is set. The count of each rule must equal the committed `rust-corpus-report.txt`, and the seeded sample of each rule
//! must be labelled in `rust-corpus-labels.txt` with the precision of its preset (`tests/support/precision.rs` of
//! `ward-analysis-engine`).
#[path = "../../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
use precision::{changed, found_places, label_problems, limit, read_corpus, rule_line};
use crate::common::{engine, repository, rules};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_api::domain::port::{DependencyResolver, DependencySupport, FileSummarizer};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::RulePreset;
use ward_lang_rust::application::checks::rust_providers;
use ward_lang_rust::domain::dependency::{RustCrate, RustDependencyResolver, RustFileSummarizer, RustProjectLayout};

/// The report name and the archive folder of each corpus, in report order.
const CORPORA: [(&str, &str); 4] =
    [("ripgrep", "ripgrep-15.2.0"), ("tokio", "tokio-tokio-1.54.1"), ("fd", "fd-10.5.2"), ("zoxide", "zoxide-0.11.0")];

fn line_of(f: &AnalysisFinding) -> String {
    let line = f.line().map_or("null".to_owned(), |l| l.to_string());
    format!("{} | {}:{} | {}", f.rule_id(), f.file().unwrap_or("null"), line, f.message())
}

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
            files.into_iter().filter_map(move |file| {
                let relative = file.strip_prefix(&base).expect("below the corpus").to_string_lossy().replace('\\', "/");
                let text = fs::read_to_string(&file).expect("utf-8 source");
                let path = format!("{name}/{relative}");
                (!is_generated_source(&path, &text)).then(|| SourceUnit::new(path, AnalysisLanguage::Rust, text).expect("a unit"))
            })
        })
        .collect()
}

#[test]
fn writes_the_findings_of_the_pinned_corpora() {
    if std::env::var_os("WARD_CORPUS_RUST").is_none() {
        return;
    }
    let target = repository().join("target");
    let root = target.join("corpus/out/rust");
    let mut selected: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.covers(AnalysisLanguage::Rust))
        .filter(|rule| RulePreset::Strict.selects_listed(rule.presets(), "") || rule.category() == "security")
        .collect();
    selected.sort_by(|a, b| a.id().cmp(b.id()));
    let selected = limit(selected);
    let (engine, frontends) = engine(CheckRegistry::new(rust_providers()).expect("registry"));
    let units = units(&root);
    let result = engine.run(&units, &frontends, &selected);
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    let mut lines: Vec<String> = result.findings().iter().map(line_of).collect();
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
    let (labels, approximations) = read_corpus(&repository().join("testdata/benchmark"), "rust-corpus");
    let (places, low) = found_places(result.findings());
    selected.iter().for_each(|rule| eprintln!("{}", rule_line(rule, &places, &low, &labels)));
    let unmet = label_problems(&selected, &places, &low, &labels, &approximations, |_| true);
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    let mut expected = reported();
    if changed().is_some() {
        // A limited run compares only the counts of its rules.
        expected.retain(|rule, _| counted.contains_key(rule));
    }
    assert_eq!(counted, expected, "the counts of rust-corpus-report.txt");
    // The gate also follows calls into the other files of the crate; that must not change a finding.
    let layout = RustProjectLayout::new(crates(&root));
    let summaries: Vec<_> = units
        .iter()
        .map(|unit| RustFileSummarizer.summarize(unit, &frontends[0].frontend().parse(unit).tree))
        .collect();
    let edges = RustDependencyResolver::new(layout.clone()).resolve(&summaries).len();
    println!("dependency edges {edges}");
    assert!(edges > units.len(), "the corpora's files are linked");
    let support = DependencySupport {
        language: AnalysisLanguage::Rust,
        summarizer: Arc::new(RustFileSummarizer),
        resolver: Arc::new(RustDependencyResolver::new(layout)),
    };
    let linked = engine.with_dependencies(vec![support]).run(&units, &frontends, &selected);
    let linked: Vec<String> = linked.findings().iter().map(line_of).collect::<BTreeSet<_>>().into_iter().collect();
    assert_eq!(linked, lines, "the findings with the Rust dependency support");
}

/// Every package of the corpora, by its manifest, with `src` as its source directory.
fn crates(root: &Path) -> Vec<RustCrate> {
    let mut manifests = Vec::new();
    CORPORA.iter().for_each(|(_, folder)| manifests_below(&root.join(folder), &mut manifests));
    manifests.sort();
    manifests
        .into_iter()
        .filter_map(|manifest| {
            let table: toml::Table = fs::read_to_string(&manifest).ok()?.parse().ok()?;
            let name = table.get("package")?.get("name")?.as_str()?.replace('-', "_");
            let directory = manifest.parent()?.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            let (folder, rest) = directory.split_once('/').map_or((directory.as_str(), ""), |(f, r)| (f, r));
            let corpus = CORPORA.iter().find(|(_, f)| *f == folder)?.0;
            let source = if rest.is_empty() { format!("{corpus}/src") } else { format!("{corpus}/{rest}/src") };
            Some(RustCrate { name, source_directory: source })
        })
        .collect()
}

fn manifests_below(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            manifests_below(&path, found);
        } else if path.file_name().is_some_and(|n| n == "Cargo.toml") {
            found.push(path);
        }
    }
}

/// The findings of each rule in the committed report of the Java run.
fn reported() -> BTreeMap<String, usize> {
    let report = repository().join("testdata/benchmark/rust-corpus-report.txt");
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
