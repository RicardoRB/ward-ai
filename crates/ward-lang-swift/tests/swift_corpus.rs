//! The Swift rules of the `strict` preset and every Swift security rule over the pinned corpora
//! (Alamofire, Food Truck, Nuke and swift-argument-parser), compared with the committed per-rule counts of
//! `testdata/benchmark/swift-corpus-report.txt`, as `SwiftCorpusSmokeTest` runs
//! them: the file and the project runs, without type facts, each finding counted once per line.
//! The test compares every line of the report but its `#` header, so the labels of
//! `swift-corpus-labels.txt` (their tp, fp and un per rule) and the formatter line are compared too.
//! It also fails when a label names no finding, when a finding of the seeded sample of 20 per rule has no label,
//! when a label has no reason, when a finding labelled fp is not listed in
//! `swift-corpus-approximations.txt` and when a rule is below its precision minimum
//! (`tests/support/precision.rs` of `ward-analysis-engine`).
//!
//! The files are linked as in a project, one module per corpus, so the taint rules follow data into other files.
//!
//! Skipped unless `WARD_CORPUS_SWIFT` is set. The sources sit in the fixed folder
//! `target/corpus/out/swift` of the repository (see `ward-frontend/tests/swift_corpus.rs`):
//!
//! ```text
//! WARD_CORPUS_SWIFT=1 cargo test -p ward-lang-swift --test swift_corpus
//! ```

mod common;

use common::{engine, repository, rules};

#[path = "../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
use precision::{changed, found_places, label_problems, limit, read_corpus, rule_line};
#[path = "../../ward-analysis-engine/tests/support/report_rows.rs"]
mod report_rows;
use report_rows::rule_rows;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_api::domain::port::{DependencyResolver, DependencySupport, FileSummarizer, LanguageFrontend};
use ward_analysis_engine::application::rule::{CheckRegistry, FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::domain::dependency::{SwiftModuleResolver, SwiftProjectLayout, SwiftTarget};
use ward_lang_swift::domain::layout::{MANIFEST, PROJECT_FILE, layout_of};
use ward_lang_swift::domain::summary::SwiftFileSummarizer;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

const SECURITY: &str = "security";
/// The extensions of the template files the binary reads for the `SYMBOLS` rules.
const TEMPLATES: [&str; 5] = ["html", "jinja", "jinja2", "j2", "txt"];
const BENCHMARK: &str = "testdata/benchmark";
const CORPORA: [(&str, &str); 4] = [
    ("alamofire", "Alamofire-5.12.2"),
    ("sample-food-truck", "sample-food-truck-3954a769e99f3cc53297d94f2b960ceb2665b3d6"),
    ("nuke", "Nuke-14.0.0"),
    ("swift-argument-parser", "swift-argument-parser-1.8.2"),
];

fn selected() -> Vec<RuleDefinition> {
    let mut chosen: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .collect();
    chosen.sort_by_key(|rule| (rule.category() == SECURITY, rule.id().to_owned()));
    chosen
}

fn collect(dir: &Path, extensions: &[&str], files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, extensions, files);
        } else if path.extension().is_some_and(|ext| extensions.iter().any(|wanted| ext == *wanted)) {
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
            collect(&root, &["swift"], &mut files);
            files.sort();
            files
                .into_iter()
                .filter_map(|file| {
                    let relative = file.strip_prefix(&root).expect("below root").to_string_lossy().replace('\\', "/");
                    let text = fs::read_to_string(&file).expect("utf-8 source");
                    let path = format!("{name}/{relative}");
                    (!is_generated_source(&path, &text)).then(|| SourceUnit::new(path, AnalysisLanguage::Swift, text).expect("unit"))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The Swift dependency support with one module per corpus, that holds every file of it; fails when it
/// links no files.
fn linking(units: &[SourceUnit], frontend: &FrontendSupport) -> DependencySupport {
    let targets: Vec<SwiftTarget> = CORPORA
        .iter()
        .map(|(name, _)| SwiftTarget { name: (*name).to_owned(), directories: vec![(*name).to_owned()], files: Vec::new(), dependencies: Vec::new() })
        .collect();
    let layout = SwiftProjectLayout::new(targets);
    let summaries: Vec<_> = units.iter().map(|unit| SwiftFileSummarizer.summarize(unit, &frontend.frontend().parse(unit).tree)).collect();
    let edges = SwiftModuleResolver::new(layout.clone()).resolve(&summaries).len();
    println!("dependency edges {edges}");
    assert!(edges > units.len(), "the corpora's files are linked");
    DependencySupport { language: AnalysisLanguage::Swift, summarizer: Arc::new(SwiftFileSummarizer), resolver: Arc::new(SwiftModuleResolver::new(layout)) }
}

fn benchmark(name: &str) -> String {
    fs::read_to_string(repository().join(BENCHMARK).join(name)).unwrap_or_default()
}

/// The places of some findings, and among them those of low confidence.
type Places = (BTreeSet<(String, String)>, BTreeSet<(String, String)>);

/// The places of the `SYMBOLS` and duplicate code rules: they need the whole project, so each corpus runs on its own
/// with the paths and the targets that `ward check` in its folder would give them, which are those
/// of its root `Package.swift` and Xcode projects, and no dependency support without either.
fn whole_project_places(
    runner: &RuleEngine,
    frontends: &[FrontendSupport],
    rules: &[RuleDefinition],
    base: &Path,
    units: &[SourceUnit],
) -> Places {
    let (mut found, mut low) = (BTreeSet::new(), BTreeSet::new());
    for (name, folder) in CORPORA {
        let prefix = format!("{name}/");
        let own: Vec<SourceUnit> = units
            .iter()
            .filter_map(|unit| unit.path().strip_prefix(&prefix).map(|path| SourceUnit::new(path, AnalysisLanguage::Swift, unit.text()).expect("unit")))
            .collect();
        let mut findings = runner.run_duplicates(&own, frontends, rules);
        if let Some(layout) = project_layout(&base.join(folder)) {
            let support = DependencySupport {
                language: AnalysisLanguage::Swift,
                summarizer: Arc::new(SwiftFileSummarizer),
                resolver: Arc::new(SwiftModuleResolver::new(layout)),
            };
            findings.extend(runner.run_symbols(&own, frontends, &[support], rules, &templates(&base.join(folder))));
        }
        let (ours, unsure) = found_places(&findings);
        let placed = |(rule, place): (String, String)| (rule, format!("{prefix}{place}"));
        found.extend(ours.into_iter().map(placed));
        low.extend(unsure.into_iter().map(placed));
    }
    (found, low)
}

/// The files of the project whose words the binary counts as used names, by path.
fn templates(root: &Path) -> BTreeMap<String, String> {
    let mut files = Vec::new();
    collect(root, &TEMPLATES, &mut files);
    files
        .into_iter()
        .filter_map(|file| {
            let relative = file.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/");
            Some((relative, fs::read_to_string(&file).ok()?))
        })
        .collect()
}

fn project_layout(root: &Path) -> Option<SwiftProjectLayout> {
    let mut texts = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(root.join(MANIFEST)) {
        texts.insert(MANIFEST.to_owned(), text);
    }
    for child in fs::read_dir(root).expect("corpus").flatten() {
        let bundle = child.file_name().to_string_lossy().into_owned();
        if bundle.ends_with(".xcodeproj")
            && let Ok(text) = fs::read_to_string(child.path().join(PROJECT_FILE))
        {
            texts.insert(format!("{bundle}/{PROJECT_FILE}"), text);
        }
    }
    (!texts.is_empty()).then(|| layout_of(&texts))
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

#[test]
fn the_corpora_give_the_committed_report() {
    if std::env::var_os("WARD_CORPUS_SWIFT").is_none() {
        return;
    }
    let base = repository().join("target/corpus/out/swift");
    let units = sources(&base);
    let rules = limit(selected());
    let (runner, frontends) = engine(CheckRegistry::new(swift_providers(parse_fragment)).expect("registry"));
    let runner = runner.with_dependencies(vec![linking(&units, &frontends[0])]);
    let result = runner.run(&units, &frontends, &rules);
    let project = runner.run_project(&units, &frontends, &rules);
    let (mut found, mut low) = found_places(result.findings().iter().chain(&project));
    let (whole, unsure) = whole_project_places(&runner, &frontends, &rules, &base, &units);
    found.extend(whole);
    low.extend(unsure);
    // `WARD_CORPUS_RULE=<id>` prints the places of one rule, to label them.
    if let Ok(wanted) = std::env::var("WARD_CORPUS_RULE") {
        found.iter().filter(|place| place.0 == wanted).for_each(|place| eprintln!("FINDING {} | {}", place.0, place.1));
    }
    let failed: Vec<String> =
        result.execution_errors().iter().filter_map(|error| error.path.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let (labels, approximations) = read_corpus(&repository().join(BENCHMARK), "swift-corpus");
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
        if not_run.contains(rule.id()) { format!("{} | not run", rule.id()) } else { rule_line(rule, &found, &low, &labels) }
    }));
    let mut problems = Vec::new();
    report.push(format_line(&units, &mut problems));
    fs::write(repository().join("target/swift-corpus-report.txt"), report.join("\n") + "\n").expect("write the report");
    // A run limited by `WARD_CORPUS_CHANGED` compares only the rows of its rules.
    let partial = changed().is_some();
    let report = if partial { rule_rows(report) } else { report };
    let committed: Vec<String> =
        benchmark("swift-corpus-report.txt").lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
    let committed = if partial {
        let ours: BTreeSet<&str> = report.iter().filter_map(|line| line.split(" | ").next()).collect();
        rule_rows(committed).into_iter().filter(|line| line.split(" | ").next().is_some_and(|id| ours.contains(id))).collect()
    } else {
        committed
    };
    let differing: Vec<String> = report
        .iter()
        .zip(&committed)
        .filter(|(ours, theirs)| ours != theirs)
        .map(|(ours, theirs)| format!("ours {ours} | committed {theirs}"))
        .collect();
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    let unmet = label_problems(&rules, &found, &low, &labels, &approximations, |_| true);
    assert!(failed.is_empty(), "files left without analysis: {failed:?}");
    assert!(problems.is_empty(), "files the formatter refuses or breaks: {problems:?}");
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    assert!(differing.is_empty() && (partial || report.len() == committed.len()), "report lines that differ: {differing:?}");
}
