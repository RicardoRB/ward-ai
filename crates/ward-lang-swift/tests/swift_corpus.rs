//! The Swift rules of the `strict` preset and every Swift security rule over the pinned corpora
//! (Alamofire and Food Truck), compared with the committed per-rule counts of
//! `testdata/benchmark/swift-corpus-report.txt`, as `SwiftCorpusSmokeTest` runs
//! them: the file and the project runs, without type facts, each finding counted once per line.
//! The test compares every line of the report but its `#` header, so the labels of
//! `swift-corpus-labels.txt` (their tp, fp and un per rule) and the formatter line are compared too.
//! It also fails when a label names no finding, when a rule has fewer than 3 labels (or fewer than
//! its findings), and when a finding labelled fp is not listed with an open issue in
//! `swift-corpus-approximations.txt`.
//!
//! Skipped unless `WARD_CORPUS_SWIFT` is set. The sources sit in the fixed folder
//! `target/corpus/out/swift` of the repository (see `ward-frontend/tests/swift_corpus.rs`):
//!
//! ```text
//! WARD_CORPUS_SWIFT=1 cargo test -p ward-lang-swift --test swift_corpus
//! ```

mod common;

use common::{engine, repository, rules};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_lang_swift::application::checks::swift_providers;

const SECURITY: &str = "security";
const SAMPLE: usize = 3;
const LABELS: [&str; 3] = ["tp", "fp", "un"];
const BENCHMARK: &str = "testdata/benchmark";
const CORPORA: [(&str, &str); 2] = [
    ("alamofire", "Alamofire-5.12.2"),
    ("sample-food-truck", "sample-food-truck-3954a769e99f3cc53297d94f2b960ceb2665b3d6"),
];

fn selected() -> Vec<RuleDefinition> {
    let mut chosen: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .collect();
    chosen.sort_by_key(|rule| (rule.category() == SECURITY, rule.id().to_owned()));
    chosen
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "swift") {
            files.push(path);
        }
    }
}

/// The sources of every corpus, each named `<corpus>/<path in the archive>`.
fn sources(base: &Path) -> Vec<SourceUnit> {
    CORPORA
        .iter()
        .flat_map(|(name, folder)| {
            let root = base.join(folder);
            let mut files = Vec::new();
            collect(&root, &mut files);
            files.sort();
            files
                .into_iter()
                .map(|file| {
                    let relative = file.strip_prefix(&root).expect("below root").to_string_lossy().replace('\\', "/");
                    let text = fs::read_to_string(&file).expect("utf-8 source");
                    SourceUnit::new(format!("{name}/{relative}"), AnalysisLanguage::Swift, text).expect("unit")
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A finding's rule and its `file:line`.
type Place = (String, String);

fn benchmark(name: &str) -> String {
    fs::read_to_string(repository().join(BENCHMARK).join(name)).unwrap_or_default()
}

/// The rows of a `rule | file:line | ...` file, `#` lines left out.
fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.splitn(4, " | ").map(|part| part.trim().to_owned()).collect())
        .collect()
}

/// The label of each labelled place.
fn labels() -> BTreeMap<Place, String> {
    rows(&benchmark("swift-corpus-labels.txt"))
        .into_iter()
        .filter(|row| row.len() >= SAMPLE)
        .map(|row| ((row[0].clone(), row[1].clone()), row[2].clone()))
        .collect()
}

/// The places an approximation lists with a reason and an issue number.
fn approximated() -> BTreeSet<Place> {
    rows(&benchmark("swift-corpus-approximations.txt"))
        .into_iter()
        .filter(|row| row.len() == 4 && row[3].split('#').skip(1).any(|n| n.starts_with(|c: char| c.is_ascii_digit())))
        .map(|row| (row[0].clone(), row[1].clone()))
        .collect()
}

/// The formatter line: every file formatted through the safety checks, its output parsed again.
fn format_line(units: &[SourceUnit], problems: &mut Vec<String>) -> String {
    let formatter = SwiftFormatter;
    let safety = FormatSafety::new(&SwiftFormatSyntax);
    let options = FormatOptions::defaults(&formatter.options());
    let mut changed = 0;
    for unit in units {
        match safety.format_safely(&formatter, &options, &unit.text().replace("\r\n", "\n")) {
            FormatResult::Refused { reason, line } => problems.push(format!("{}:{line}: refused: {reason}", unit.path())),
            FormatResult::Formatted(text) => {
                changed += 1;
                let written = SourceUnit::new(unit.path(), AnalysisLanguage::Swift, text).expect("unit");
                if !SwiftFrontend.parse(&written).diagnostics.is_empty() {
                    problems.push(format!("{}: the formatted file has syntax errors", unit.path()));
                }
            }
            FormatResult::Unchanged => {}
        }
    }
    format!("ward format | files {} | need formatting {changed} | refused or broken {}", units.len(), problems.len())
}

fn rule_line(rule: &RuleDefinition, found: &BTreeSet<Place>, labels: &BTreeMap<Place, String>) -> String {
    let places: Vec<&Place> = found.iter().filter(|place| place.0 == rule.id()).collect();
    let count = |label: &str| places.iter().filter(|place| labels.get(**place).is_some_and(|l| l == label)).count();
    let [tp, fp, un] = LABELS.map(count);
    let prefix = if rule.category() == SECURITY { "security | " } else { "" };
    format!("{prefix}{} | findings {} | labelled {} | tp {tp} | fp {fp} | un {un}", rule.id(), places.len(), tp + fp + un)
}

#[test]
fn the_corpora_give_the_committed_report() {
    if std::env::var_os("WARD_CORPUS_SWIFT").is_none() {
        return;
    }
    let units = sources(&repository().join("target/corpus/out/swift"));
    let rules = selected();
    let (runner, frontends) = engine(CheckRegistry::new(swift_providers()).expect("registry"));
    let result = runner.run(&units, &frontends, &rules);
    let project = runner.run_project(&units, &frontends, &rules);
    let found: BTreeSet<Place> = result
        .findings()
        .iter()
        .chain(&project)
        .map(|f| (f.rule_id().to_owned(), format!("{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0))))
        .collect();
    // `WARD_CORPUS_RULE=<id>` prints the places of one rule, to label them.
    if let Ok(wanted) = std::env::var("WARD_CORPUS_RULE") {
        found.iter().filter(|place| place.0 == wanted).for_each(|place| eprintln!("FINDING {} | {}", place.0, place.1));
    }
    let failed: Vec<String> =
        result.execution_errors().iter().filter_map(|error| error.path.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let labels = labels();
    let not_run: BTreeSet<&str> = result.not_run().iter().map(|rule| rule.rule_id.as_str()).collect();
    let mut report: Vec<String> = CORPORA
        .iter()
        .map(|(name, _)| {
            let prefix = format!("{name}/");
            let files = units.iter().filter(|unit| unit.path().starts_with(&prefix)).count();
            let broken = failed.iter().filter(|path| path.starts_with(&prefix)).count();
            format!("{name} | files {files} | not analysed {broken}")
        })
        .collect();
    report.push(format!("rules {} | not run (need type facts) {} | findings {}", rules.len(), not_run.len(), found.len()));
    report.extend(rules.iter().map(|rule| {
        if not_run.contains(rule.id()) { format!("{} | not run", rule.id()) } else { rule_line(rule, &found, &labels) }
    }));
    let mut problems = Vec::new();
    report.push(format_line(&units, &mut problems));
    let committed: Vec<String> =
        benchmark("swift-corpus-report.txt").lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
    let differing: Vec<String> = report
        .iter()
        .zip(&committed)
        .filter(|(ours, theirs)| ours != theirs)
        .map(|(ours, theirs)| format!("ours {ours} | committed {theirs}"))
        .collect();
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    let without_finding: Vec<&Place> = labels.keys().filter(|place| !found.contains(*place)).collect();
    let under_labelled: Vec<&str> = rules
        .iter()
        .map(RuleDefinition::id)
        .filter(|id| {
            let labelled = labels.keys().filter(|place| place.0 == *id).count();
            labelled < SAMPLE.min(found.iter().filter(|place| place.0 == *id).count())
        })
        .collect();
    let listed = approximated();
    let unlisted: Vec<&Place> =
        found.iter().filter(|place| labels.get(*place).is_some_and(|l| l == "fp") && !listed.contains(*place)).collect();
    assert!(failed.is_empty(), "files left without analysis: {failed:?}");
    assert!(problems.is_empty(), "files the formatter refuses or breaks: {problems:?}");
    assert!(without_finding.is_empty(), "labels without a finding: {without_finding:?}");
    assert!(under_labelled.is_empty(), "rules with too few labels: {under_labelled:?}");
    assert!(unlisted.is_empty(), "false positives without an approximation with a reason and an open issue: {unlisted:?}");
    assert!(differing.is_empty() && report.len() == committed.len(), "report lines that differ: {differing:?}");
}
