//! The Swift rules of the `strict` preset and every Swift security rule over the pinned corpora
//! (Alamofire and Food Truck), compared with the committed per-rule counts of
//! `ward-cli/src/test/resources/benchmark/swift-corpus-report.txt`, as `SwiftCorpusSmokeTest` runs
//! them: the file and the project runs, without type facts, each finding counted once per line.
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
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_lang_swift::application::checks::swift_providers;

const SECURITY: &str = "security";
const CORPORA: [(&str, &str); 2] = [
    ("alamofire", "Alamofire-5.12.2"),
    ("sample-food-truck", "sample-food-truck-3954a769e99f3cc53297d94f2b960ceb2665b3d6"),
];

fn selected() -> Vec<RuleDefinition> {
    let mut chosen: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .collect();
    chosen.sort_by(|left, right| left.id().cmp(right.id()));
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

/// The committed `findings N` of each rule, and the total of the corpora's `files N` lines.
fn committed(report: &str) -> (usize, BTreeMap<String, usize>) {
    let mut files = 0;
    let mut counts = BTreeMap::new();
    for line in report.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split(" | ").filter(|field| *field != SECURITY).collect();
        let corpus = CORPORA.iter().any(|(name, _)| fields[0] == *name);
        if let Some(rest) = fields.get(1).and_then(|f| f.strip_prefix("files ")).filter(|_| corpus) {
            files += rest.parse::<usize>().expect("file count");
        } else if let Some(count) = fields.get(1).and_then(|f| f.strip_prefix("findings ")) {
            counts.insert(fields[0].to_owned(), count.parse().expect("count"));
        }
    }
    (files, counts)
}

#[test]
fn the_corpora_report_the_committed_counts() {
    if std::env::var_os("WARD_CORPUS_SWIFT").is_none() {
        return;
    }
    let units = sources(&repository().join("target/corpus/out/swift"));
    let rules = selected();
    let (runner, frontends) = engine(CheckRegistry::new(swift_providers()).expect("registry"));
    let result = runner.run(&units, &frontends, &rules);
    let project = runner.run_project(&units, &frontends, &rules);
    let mut found: BTreeMap<String, BTreeSet<(String, usize)>> = BTreeMap::new();
    for finding in result.findings().iter().chain(&project) {
        let place = (finding.file().unwrap_or_default().to_owned(), finding.line().unwrap_or(0));
        found.entry(finding.rule_id().to_owned()).or_default().insert(place);
    }
    let text = fs::read_to_string(repository().join("ward-cli/src/test/resources/benchmark/swift-corpus-report.txt"))
        .expect("report");
    let (files, counts) = committed(&text);
    let not_run: Vec<&str> = result.not_run().iter().map(|rule| rule.rule_id.as_str()).collect();
    let mut differing = Vec::new();
    for rule in rules.iter().filter(|rule| !not_run.contains(&rule.id())) {
        let ours = found.get(rule.id()).map_or(0, BTreeSet::len);
        let theirs = counts.get(rule.id()).copied().unwrap_or(0);
        if ours != theirs {
            differing.push(format!("{} ours {ours} committed {theirs}", rule.id()));
        }
    }
    eprintln!("swift corpus: files {} of {files}, rules {}, not run {not_run:?}", units.len(), rules.len());
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    let unanalysed: Vec<_> = result.execution_errors().iter().filter(|error| error.path.is_some()).take(5).collect();
    assert_eq!(units.len(), files, "files analysed");
    assert!(unanalysed.is_empty(), "files left without analysis: {unanalysed:?}");
    assert_eq!(not_run, ["ward:swift/typesafe-array-init"], "rules that need type facts");
    assert!(differing.is_empty(), "rules that differ: {differing:?}");
}
