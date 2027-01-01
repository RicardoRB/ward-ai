//! The Rust rules of the `strict` preset and every Rust security rule over the pinned ripgrep, tokio, fd and zoxide
//! sources, each project on its own as `ward check` runs it, with the compiler's type facts (`corpus_project.rs`).
//! The extracted archives are read from `target/corpus/out/rust`, which `fetch-corpora.sh` fills; the findings are
//! written to `target/rust-corpus-findings.txt`, each path below the name of its corpus, and the report to
//! `target/rust-corpus-report.txt`, which replaces the committed one. Skipped unless `WARD_CORPUS_RUST` is set; it
//! needs the `rust-src` component. A package without facts is named on stderr. The count of each rule must equal the
//! committed `rust-corpus-report.txt`, and the seeded sample of each rule must be labelled in `rust-corpus-labels.txt`
//! with the precision of its preset (`tests/support/precision.rs` of `ward-analysis-engine`).
#[path = "../../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
use precision::{changed, found_places, label_problems, limit, read_corpus, rule_line};
use crate::common::{repository, rules};
use crate::corpus_project::{CorpusProject, ProjectRun, WithoutFacts, in_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};

/// The report name and the archive folder of each corpus, in report order.
const CORPORA: [(&str, &str); 4] =
    [("ripgrep", "ripgrep-15.2.0"), ("tokio", "tokio-tokio-1.54.1"), ("fd", "fd-10.5.2"), ("zoxide", "zoxide-0.11.0")];

fn line_of(f: &AnalysisFinding) -> String {
    let line = f.line().map_or("null".to_owned(), |l| l.to_string());
    format!("{} | {}:{} | {}", f.rule_id(), f.file().unwrap_or("null"), line, f.message())
}

/// What the projects gave together: the findings below their corpus names, the row of each
/// project, the rules not run and the files and links of all.
#[derive(Default)]
struct Corpus {
    findings: Vec<AnalysisFinding>,
    rows: String,
    not_run: BTreeSet<String>,
    files: usize,
    edges: usize,
}

impl Corpus {
    fn add(&mut self, name: &str, files: usize, run: &ProjectRun) {
        assert!(run.result.execution_errors().is_empty(), "{name}: {:?}", run.result.execution_errors());
        for package in &run.without_facts {
            let WithoutFacts { directory, name: package, files } = package;
            eprintln!("{name}: no facts for package {package} ({directory}): no expression of its files has a known type; {files} Rust files");
        }
        eprintln!("{name}: files {files} | with facts {} | {:.1} s", run.files_with_facts, run.seconds);
        self.findings.extend(run.result.findings().iter().chain(&run.duplicates).map(|finding| in_folder(finding, name)));
        self.not_run.extend(run.result.not_run().iter().map(|rule| rule.rule_id.clone()));
        let _ = writeln!(self.rows, "{name} | files {files} | not analysed {}", run.not_analysed);
        self.files += files;
        self.edges += run.edges;
    }
}

fn run_corpora(root: &Path, selected: &[RuleDefinition]) -> Corpus {
    let mut corpus = Corpus::default();
    for (name, folder) in CORPORA {
        let project = CorpusProject::read(&root.join(folder));
        corpus.add(name, project.units.len(), &project.run(selected));
    }
    corpus
}

/// The report in the form of the committed one, under its `#` lines.
fn report(corpus: &Corpus, counted: &BTreeMap<String, usize>, total: usize) -> String {
    let mut text: String = committed_report().lines().filter(|line| line.starts_with('#')).map(|line| format!("{line}\n")).collect();
    text.push_str(&corpus.rows);
    let _ = writeln!(text, "rules {} | not run (need type facts) {} | findings {total}", counted.len(), corpus.not_run.len());
    counted.iter().for_each(|(rule, count)| {
        let _ = writeln!(text, "{rule} | findings {count}");
    });
    text
}

#[test]
fn writes_the_findings_of_the_pinned_corpora() {
    if std::env::var_os("WARD_CORPUS_RUST").is_none() {
        return;
    }
    let target = repository().join("target");
    let mut selected: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.covers(AnalysisLanguage::Rust))
        .filter(|rule| RulePreset::Strict.selects_listed(rule.presets(), "") || rule.category() == "security")
        .collect();
    selected.sort_by(|a, b| a.id().cmp(b.id()));
    let selected = limit(selected);
    let corpus = run_corpora(&target.join("corpus/out/rust"), &selected);
    let mut lines: Vec<String> = corpus.findings.iter().map(line_of).collect();
    lines.sort();
    lines.dedup();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(target.join("rust-corpus-findings.txt"), text).expect("written");
    println!("rules {} | findings {}", selected.len(), lines.len());
    let mut counted: BTreeMap<String, usize> = selected.iter().map(|rule| (rule.id().to_owned(), 0)).collect();
    for line in &lines {
        let rule = line.split(" | ").next().unwrap_or_default();
        *counted.entry(rule.to_owned()).or_default() += 1;
    }
    fs::write(target.join("rust-corpus-report.txt"), report(&corpus, &counted, lines.len())).expect("written");
    println!("dependency edges {}", corpus.edges);
    assert!(corpus.edges > corpus.files, "the corpora's files are linked");
    let (labels, approximations) = read_corpus(&repository().join("testdata/benchmark"), "rust-corpus");
    let (places, low) = found_places(&corpus.findings);
    selected.iter().for_each(|rule| eprintln!("{}", rule_line(rule, &places, &low, &labels)));
    let unmet = label_problems(&selected, &places, &low, &labels, &approximations, |_| true);
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    let mut expected = reported();
    if changed().is_some() {
        // A limited run compares only the counts of its rules.
        expected.retain(|rule, _| counted.contains_key(rule));
    }
    assert_eq!(counted, expected, "the counts of rust-corpus-report.txt");
}

/// A package whose only file belongs to no Cargo target is named and its typed rules report nothing.
#[test]
fn the_corpus_run_names_the_packages_that_have_no_facts() {
    let source = "pub fn check(done: bool) {\n    assert_eq!(done, true);\n}\n";
    let manifest = |name: &str| format!("[package]\nname = \"{name}\"\nedition = \"2021\"\n");
    let unit = |path: &str| SourceUnit::new(path, AnalysisLanguage::Rust, source).expect("unit");
    let project = CorpusProject {
        units: vec![unit("rooted/src/lib.rs"), unit("rootless/tools/check.rs")],
        manifests: ["rooted", "rootless"].map(|name| (format!("{name}/Cargo.toml"), manifest(name))).into(),
    };
    let selected: Vec<_> = rules().into_iter().filter(|rule| rule.id() == "ward:rust/bool-assert-comparison").collect();
    let run = project.run(&selected);
    let rootless = WithoutFacts { directory: "rootless".to_owned(), name: "rootless".to_owned(), files: 1 };
    assert_eq!(run.without_facts, [rootless]);
    assert_eq!(run.files_with_facts, 1);
    let found: Vec<_> = run.result.findings().iter().filter_map(AnalysisFinding::file).collect();
    assert_eq!(found, ["rooted/src/lib.rs"]);
}

fn committed_report() -> String {
    fs::read_to_string(repository().join("testdata/benchmark/rust-corpus-report.txt")).expect("report")
}

/// The findings of each rule in the committed report.
fn reported() -> BTreeMap<String, usize> {
    committed_report()
        .lines()
        .filter(|line| line.starts_with("ward:"))
        .map(|line| {
            let fields: Vec<&str> = line.split(" | ").collect();
            let count = fields[1].trim_start_matches("findings ").parse().expect("a count");
            (fields[0].to_owned(), count)
        })
        .collect()
}
