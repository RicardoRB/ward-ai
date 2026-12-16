//! The TypeScript rules of the `strict` preset and every TypeScript security rule over hono and zod,
//! and the same for JavaScript over express and fastify, compared with the committed per-rule
//! counts of `testdata/benchmark/typescript-corpus-report.txt` and `javascript-corpus-report.txt`.
//! The engine is the one of the `ward` gate, with the Node dependency analysis of each project, and
//! each finding is counted once per rule, file and line. Each run also fails when a file is left
//! without analysis, when a label names no finding, when a finding of the seeded sample of 20 per
//! rule has no label, when a finding labelled fp is not listed in `<corpus>-approximations.txt`,
//! and when a rule is below the precision minimum of its preset (`tests/support/precision.rs` of
//! `ward-analysis-engine`).
//!
//! Skipped unless `WARD_CORPUS_TYPESCRIPT` or `WARD_CORPUS_JAVASCRIPT` is set. The sources are the
//! archives of the groups `typescript` and `javascript` that `testdata/corpus/fetch-corpora.sh`
//! unpacks into `target/corpus/out`. `WARD_CORPUS_RULE=a,b` runs only those rules and prints each
//! of their findings, and skips the comparison. The run writes `target/<corpus>-corpus-report.txt`.
#![forbid(unsafe_code)]

#[path = "../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;

use precision::{Place, changed, found_places, label_problems, limit, read_corpus, rule_line};
#[path = "../../ward-analysis-engine/tests/support/report_rows.rs"]
mod report_rows;
use report_rows::rule_rows;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleDefinition, RulePreset, is_wanted};
use ward_cli::application::analysis::{DependencyAdapters, TypeFactsAdapters};
use ward_cli::infrastructure::analysis::{NodeDependencyAdapters, NodeTypeFactsAdapters, bundled_toolkit};

const SKIPPED_FOLDERS: [&str; 4] = ["target", "build", "dist", "mutants"];
const SECURITY: &str = "security";
const SYNTAX: &str = "syntax";
const BENCHMARK: &str = "testdata/benchmark";

/// A corpus: its report prefix, the language of its rules and files, and its projects (report name, folder).
struct Corpus {
    prefix: &'static str,
    language: AnalysisLanguage,
    rules: &'static str,
    group: &'static str,
    projects: &'static [(&'static str, &'static str)],
}

const TYPESCRIPT: Corpus = Corpus {
    prefix: "typescript-corpus",
    language: AnalysisLanguage::TypeScript,
    rules: "ward:typescript/",
    group: "typescript",
    projects: &[("hono", "hono-5.0.1"), ("zod", "zod-4.6.7")],
};

const JAVASCRIPT: Corpus = Corpus {
    prefix: "javascript-corpus",
    language: AnalysisLanguage::JavaScript,
    rules: "ward:javascript/",
    group: "javascript",
    projects: &[("express", "express-5.3.0"), ("fastify", "fastify-5.12.8")],
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&path, files),
            Ok(kind) if kind.is_file() => files.push(path),
            _ => {}
        }
    }
}

fn language(name: &str) -> Option<AnalysisLanguage> {
    match name.rsplit('.').next()? {
        "ts" | "tsx" | "mts" | "cts" => Some(AnalysisLanguage::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(AnalysisLanguage::JavaScript),
        _ => None,
    }
}

/// The sources of the corpus language below `root`, with root-relative paths, in path order.
fn units(root: &Path, wanted: AnalysisLanguage) -> Vec<SourceUnit> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    files
        .iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            let name = path.file_name()?.to_string_lossy().into_owned();
            let folders: Vec<&str> = relative.split('/').collect();
            let skipped = relative.contains("node_modules")
                || name.ends_with(".d.ts")
                || [".min.js", ".min.mjs", ".min.cjs"].iter().any(|end| name.ends_with(end))
                || folders[..folders.len() - 1].iter().any(|folder| SKIPPED_FOLDERS.contains(folder));
            let language = language(&name).filter(|found| !skipped && *found == wanted)?;
            let text = fs::read_to_string(path).ok()?;
            if is_generated_source(&relative, &text) {
                return None;
            }
            SourceUnit::new(&relative, language, &text).ok()
        })
        .collect()
}

/// The rules of the corpus language in the strict preset, and its security rules, in id order.
fn selected(corpus: &Corpus) -> Vec<RuleDefinition> {
    let only: Vec<String> = std::env::var("WARD_CORPUS_RULE").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default();
    let mut chosen: Vec<RuleDefinition> = bundled_toolkit()
        .catalog
        .into_iter()
        .filter(|rule| rule.id().starts_with(corpus.rules))
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .filter(|rule| only.is_empty() || only.iter().any(|id| id == rule.id()))
        .collect();
    chosen.sort_by(|a, b| a.id().cmp(b.id()));
    limit(chosen)
}

/// What one project gave: its places (path prefixed with the project name), the low-confidence
/// ones, the files left without analysis and the file count.
struct Run {
    found: BTreeSet<Place>,
    low: BTreeSet<Place>,
    failed: BTreeSet<String>,
    files: usize,
}

fn run(name: &str, root: &Path, corpus: &Corpus, rules: &[RuleDefinition]) -> Run {
    let units = units(root, corpus.language);
    let toolkit = bundled_toolkit();
    let dependencies = NodeDependencyAdapters.for_project(root, &units);
    // The gate gives each frontend the native type facts of the project; without them every typed rule is unknown.
    let typed = NodeTypeFactsAdapters.for_project(root);
    let frontends: Vec<_> = toolkit
        .frontends
        .iter()
        .map(|support| typed.iter().find(|(language, _)| *language == support.language()).map_or_else(|| support.clone(), |(_, facts)| support.clone().with_type_facts(facts.clone())))
        .collect();
    // The gate gives each frontend the manifests of the project too, as the runtime globals a config declares.
    let files = manifests(root);
    let texts: BTreeMap<String, String> = files.paths().filter_map(|path| files.text(path).map(|text| (path.to_owned(), text.to_owned()))).collect();
    let frontends: Vec<_> = frontends.iter().map(|support| support.for_units(&units, &texts, &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect();
    let result = toolkit.engine.clone().with_dependencies(dependencies).run(&units, &frontends, rules);
    // The gate runs the rules that read the manifests of the project in a stage of their own.
    // The project stage of the gate also reads the JavaScript files of a TypeScript project.
    let mut project_units = units.clone();
    if corpus.language == AnalysisLanguage::TypeScript {
        project_units.extend(self::units(root, AnalysisLanguage::JavaScript));
    }
    let project = toolkit.engine.run_project_with_files(&project_units, &frontends, rules, &files);
    let prefix = |(rule, place): Place| (rule, format!("{name}/{place}"));
    let (found, low) = found_places(result.findings().iter().chain(&project));
    for error in result.execution_errors().iter().filter(|error| error.rule_id.is_none()) {
        eprintln!("NOT-ANALYSED {name}/{} | {}", error.path.as_deref().unwrap_or_default(), error.reason);
    }
    for f in result.findings().iter().filter(|f| f.rule_id() == SYNTAX) {
        eprintln!("SYNTAX {name}/{}:{} | {}", f.file().unwrap_or_default(), f.line().unwrap_or(0), f.message());
    }
    let failed = result
        .execution_errors()
        .iter()
        .filter(|error| error.rule_id.is_none())
        .filter_map(|error| error.path.clone())
        .chain(result.findings().iter().filter(|f| f.rule_id() == SYNTAX).filter_map(|f| f.file().map(str::to_owned)))
        .map(|path| format!("{name}/{path}"))
        .collect();
    if std::env::var_os("WARD_CORPUS_DUMP").is_some() {
        let lines: Vec<String> = result
            .findings()
            .iter()
            .map(|f| format!("{} | {name}/{}:{} | {}", f.rule_id(), f.file().unwrap_or_default(), f.line().unwrap_or(0), f.message()))
            .collect();
        let path = repository().join(format!("target/{}-findings.txt", corpus.prefix));
        let mut text = fs::read_to_string(&path).unwrap_or_default();
        text.push_str(&(lines.join("\n") + "\n"));
        fs::write(path, text).expect("write the findings");
    }
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        for f in result.findings().iter().chain(&project) {
            let low = if f.certainty() == Certainty::Low { " [low]" } else { "" };
            eprintln!("FINDING {} | {name}/{}:{}:{} | {}{low}", f.rule_id(), f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0), f.message());
        }
    }
    Run { found: found.into_iter().map(prefix).collect(), low: low.into_iter().map(prefix).collect(), failed, files: units.len() }
}

/// The manifest files of a project as the gate reads them: the names of `node_manifests` (a
/// `prefix*suffix` glob for the tsconfig variants) as text, and the path of every file.
fn manifests(root: &Path) -> ProjectFiles {
    let names = ward_lang_node::infrastructure::support::node_manifests();
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut texts = BTreeMap::new();
    let mut existing = BTreeSet::new();
    for path in &files {
        let Ok(relative) = path.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")) else {
            continue;
        };
        if relative.contains("node_modules") {
            continue;
        }
        existing.insert(relative.clone());
        if let Some(text) = is_wanted(&names, &relative).then(|| fs::read_to_string(path).ok()).flatten() {
            texts.insert(relative, text);
        }
    }
    ProjectFiles::with_existing(texts, existing)
}

fn benchmark(name: &str) -> String {
    fs::read_to_string(repository().join(BENCHMARK).join(name)).unwrap_or_default()
}

/// The report of a corpus is compared line by line with the committed one, but for the `#` header.
fn corpus_gives_the_committed_report(corpus: &Corpus) {
    let start = Instant::now();
    let _ = fs::remove_file(repository().join(format!("target/{}-findings.txt", corpus.prefix)));
    let rules = selected(corpus);
    let base = repository().join("target/corpus/out").join(corpus.group);
    let runs: Vec<(&str, Run)> = corpus.projects.iter().map(|(name, folder)| (*name, run(name, &base.join(folder), corpus, &rules))).collect();
    eprintln!("run: {} rules, {:.1}s", rules.len(), start.elapsed().as_secs_f64());
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        return;
    }
    let (mut found, mut low, mut failed) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for (_, project) in &runs {
        found.extend(project.found.iter().cloned());
        low.extend(project.low.iter().cloned());
        failed.extend(project.failed.iter().cloned());
    }
    let (labels, approximations) = read_corpus(&repository().join(BENCHMARK), corpus.prefix);
    let mut report: Vec<String> = runs
        .iter()
        .map(|(name, project)| {
            let prefix = format!("{name}/");
            format!("{name} | files {} | not analysed {}", project.files, failed.iter().filter(|path| path.starts_with(&prefix)).count())
        })
        .collect();
    report.push(format!("rules {} | findings {}", rules.len(), found.len()));
    report.extend(rules.iter().map(|rule| rule_line(rule, &found, &low, &labels)));
    // A run limited by `WARD_CORPUS_CHANGED` compares only the rows of its rules.
    let partial = changed().is_some();
    let report = if partial { rule_rows(report) } else { report };
    let committed: Vec<String> = benchmark(&format!("{}-report.txt", corpus.prefix)).lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
    fs::write(repository().join(format!("target/{}-report.txt", corpus.prefix)), report.join("\n") + "\n").expect("write the report");
    // a security row is `security | <rule> | ...`: the rule names it, the first field is the same for all
    let key = |line: &str| {
        let mut fields = line.split(" | ");
        let first = fields.next().unwrap_or_default();
        if first == "security" { format!("{first} | {}", fields.next().unwrap_or_default()) } else { first.to_owned() }
    };
    let theirs: BTreeMap<String, &String> = committed.iter().map(|line| (key(line), line)).collect();
    let differing: Vec<String> = report
        .iter()
        .filter(|ours| theirs.get(&key(ours)).is_none_or(|committed| committed != ours))
        .map(|ours| format!("ours {ours} | committed {}", theirs.get(&key(ours)).map_or("-", |line| line.as_str())))
        .collect();
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    let unmet = label_problems(&rules, &found, &low, &labels, &approximations, |_| true);
    assert!(failed.is_empty(), "files left without analysis: {failed:?}");
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    assert!(differing.is_empty() && (partial || report.len() == committed.len()), "{} report lines differ: {differing:?}", differing.len());
}

#[test]
fn the_typescript_corpora_give_the_committed_report() {
    if std::env::var_os("WARD_CORPUS_TYPESCRIPT").is_some() {
        corpus_gives_the_committed_report(&TYPESCRIPT);
    }
}

#[test]
fn the_javascript_corpora_give_the_committed_report() {
    if std::env::var_os("WARD_CORPUS_JAVASCRIPT").is_some() {
        corpus_gives_the_committed_report(&JAVASCRIPT);
    }
}
