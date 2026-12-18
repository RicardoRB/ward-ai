//! The Kotlin rules of the `strict` preset and every Kotlin security rule over the five pinned corpora
//! (Okio, Spring PetClinic Kotlin, Ktor samples, kotlinx.serialization and Moshi), compared with the
//! committed per-rule counts of `testdata/benchmark/kotlin-corpus-report.txt`, as
//! `KotlinCorpusSmokeTest` runs them: one run over every file, no type facts (the rules that need
//! them are listed as not run), each finding counted once per line. The report holds the totals of
//! all five projects, so the test runs all five; it compares every line but the `#` header.
//! It also fails when a file is left without analysis, when a label names no finding, when a finding of the
//! seeded sample of 20 per rule has no label, when a label has no reason, when a finding labelled fp is
//! not listed in `kotlin-corpus-approximations.txt` and when a rule is below its precision minimum
//! (`tests/support/precision.rs` of `ward-analysis-engine`).
//!
//! Skipped unless `WARD_CORPUS_KOTLIN` is set. The sources sit in the folder `target/corpus/out/kotlin`
//! of the repository (`sh testdata/corpus/fetch-corpora.sh testdata/corpus/archives.txt <cache> target/corpus/out kotlin`):
//!
//! ```text
//! WARD_CORPUS_KOTLIN=1 cargo test --release -p ward-lang-jvm --test kotlin_corpus -- --nocapture
//! ```

#[path = "../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
#[path = "../../ward-analysis-engine/tests/support/target_gate.rs"]
mod target_gate;
use precision::{changed, found_places, label_problems, limit, read_corpus, rule_line};
#[path = "../../ward-analysis-engine/tests/support/report_rows.rs"]
mod report_rows;
use report_rows::rule_rows;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine, RuleFile,
    parse_modifier_table,
};
use ward_analysis_engine::domain::check::{ModifierTable, is_generated_source};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RulePreset};
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::flow::KotlinControlFlow;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;
use ward_lang_jvm::infrastructure::builtins::KotlinBuiltins;
use ward_lang_jvm::application::checks::kotlin_providers;
use ward_lang_jvm::application::JVM_RULE_FILES;

const SECURITY: &str = "security";
const SYNTAX: &str = "syntax";
const BENCHMARK: &str = "testdata/benchmark";
/// The report name of each project and the folder its archive extracts to, in report order.
const CORPORA: [(&str, &str); 5] = [
    ("okio", "okio-parent-3.18.2"),
    ("spring-petclinic-kotlin", "spring-petclinic-kotlin-3.2.0"),
    ("ktor-samples", "ktor-samples-e9763d69954723094da05c3d57b34755b9a1359a"),
    ("kotlinx-serialization", "kotlinx.serialization-1.13.0"),
    ("moshi", "moshi-parent-1.15.0"),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    JVM_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| name.contains("/kotlin/"))
        .map(|name| repository().join("crates/ward-lang-jvm/resources").join(name))
        .collect()
}

/// The Kotlin rules of the strict preset and the Kotlin security rules, in id order.
fn selected() -> Vec<RuleDefinition> {
    let mut chosen: Vec<_> = rule_files()
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::Kotlin))
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .collect();
    chosen.sort_by(|a, b| a.id().cmp(b.id()));
    chosen
}

struct KotlinModifiers(ModifierTable);

impl ModifierTables for KotlinModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

fn support() -> FrontendSupport {
    FrontendSupport::new(AnalysisLanguage::Kotlin, Arc::new(KotlinFrontend))
        .with_scopes(Arc::new(KotlinScopes::new(Arc::new(KotlinBuiltins))))
        .with_flow(Arc::new(KotlinControlFlow))
        .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint])
}

/// An engine over the Kotlin frontend, its scopes and control flow, without type facts.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("crates/ward-lang-jvm/resources/rules/modifiers/kotlin.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table("kotlin.toml", &text).expect("modifier table");
    let registry = CheckRegistry::new(kotlin_providers()).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(KotlinModifiers(table)));
    (RuleEngine::new(Arc::new(matcher)), vec![support()])
}

/// `WARD_CORPUS_RULE=a,b` runs only the rules with those ids and prints each of their findings
/// (`rule | file:line:column | message`) with the errors of the run, and skips the comparison.
fn only(rules: Vec<RuleDefinition>) -> Vec<RuleDefinition> {
    let rules = limit(rules);
    let Ok(wanted) = std::env::var("WARD_CORPUS_RULE") else {
        return rules;
    };
    rules.into_iter().filter(|rule| wanted.split(',').any(|id| id == rule.id())).collect()
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "kt") {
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
                .filter_map(|file| {
                    let relative = file.strip_prefix(&root).expect("below root").to_string_lossy().replace('\\', "/");
                    let text = fs::read_to_string(&file).expect("utf-8 source");
                    let path = format!("{name}/{relative}");
                    (!is_generated_source(&path, &text)).then(|| SourceUnit::new(path, AnalysisLanguage::Kotlin, text).expect("unit"))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn benchmark(name: &str) -> String {
    fs::read_to_string(repository().join(BENCHMARK).join(name)).unwrap_or_default()
}

/// The files of one corpus that no analysis reached: a unit-wide error or a syntax finding.
fn not_analysed(failed: &BTreeSet<String>, name: &str) -> usize {
    let prefix = format!("{name}/");
    failed.iter().filter(|path| path.starts_with(&prefix)).count()
}

#[test]
fn the_corpora_give_the_committed_report() {
    if std::env::var_os("WARD_CORPUS_KOTLIN").is_none() {
        return;
    }
    let rules = selected();
    let committed_ids: BTreeSet<String> =
        benchmark("kotlin-corpus-report.txt").lines().filter_map(|l| l.strip_prefix("ward:")).filter_map(|l| l.split(" | ").next()).map(|id| format!("ward:{id}")).collect();
    let ours: BTreeSet<String> = rules.iter().map(|rule| rule.id().to_owned()).collect();
    let (absent, extra): (Vec<_>, Vec<_>) = (committed_ids.difference(&ours).collect(), ours.difference(&committed_ids).collect());
    eprintln!("rules absent from the Rust catalog: {absent:?}\nrules the report does not list: {extra:?}");
    if std::env::var("WARD_CORPUS_KOTLIN").is_ok_and(|v| v == "ids") {
        return;
    }
    let start = Instant::now();
    let rules = only(rules);
    let units = sources(&repository().join("target/corpus/out/kotlin"));
    let (runner, frontends) = engine();
    let result = runner.run(&units, &frontends, &rules);
    let project = runner.run_project(&units, &frontends, &rules);
    eprintln!("run: {} files, {:.1}s", units.len(), start.elapsed().as_secs_f64());
    let errors: BTreeSet<String> =
        result.execution_errors().iter().filter_map(|e| Some(format!("{} | {}", e.rule_id.as_ref()?, e.reason))).collect();
    errors.iter().for_each(|error| eprintln!("  rule error: {error}"));
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        for f in result.findings().iter().chain(&project) {
            eprintln!("FINDING {} | {}:{}:{} | {}", f.rule_id(), f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0), f.message());
        }
        return;
    }
    let gated = target_gate::gated(result.findings().iter().chain(&project).cloned().collect(), &rules, CORPORA.iter().map(|(name, folder)| (format!("{name}/"), repository().join("target/corpus/out/kotlin").join(folder))).collect());
    let (found, low) = found_places(gated.iter());
    if std::env::var_os("WARD_CORPUS_DUMP").is_some() {
        // The places of the run, for the one who labels them: `rule | file:line | low or high`.
        let lines: Vec<String> = found.iter().map(|place| format!("{} | {} | {}", place.0, place.1, if low.contains(place) { "low" } else { "high" })).collect();
        fs::write(repository().join("target/kotlin-corpus-findings.txt"), lines.join("\n") + "\n").expect("write the findings");
    }
    let failed: BTreeSet<String> = result
        .execution_errors()
        .iter()
        .filter(|error| error.rule_id.is_none())
        .filter_map(|error| error.path.clone())
        .chain(
            result
                .findings()
                .iter()
                .filter(|f| f.rule_id() == SYNTAX)
                .filter_map(|f| f.file().map(str::to_owned)),
        )
        .collect();
    let (labels, approximations) = read_corpus(&repository().join(BENCHMARK), "kotlin-corpus");
    let not_run: BTreeSet<&str> = result.not_run().iter().map(|rule| rule.rule_id.as_str()).collect();
    let mut report: Vec<String> = CORPORA
        .iter()
        .map(|(name, _)| {
            let prefix = format!("{name}/");
            let files = units.iter().filter(|unit| unit.path().starts_with(&prefix)).count();
            format!("{name} | files {files} | not analysed {}", not_analysed(&failed, name))
        })
        .collect();
    report.push(format!("rules {} | not run (need type facts) {} | findings {}", rules.len(), not_run.len(), found.len()));
    report.extend(rules.iter().map(|rule| {
        if not_run.contains(rule.id()) { format!("{} | not run", rule.id()) } else { rule_line(rule, &found, &low, &labels) }
    }));
    // A run limited by `WARD_CORPUS_CHANGED` compares only the rows of its rules.
    let partial = changed().is_some();
    let report = if partial { rule_rows(report) } else { report };
    let committed: Vec<String> =
        benchmark("kotlin-corpus-report.txt").lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
    fs::write(repository().join("target/kotlin-corpus-report.txt"), report.join("\n") + "\n").expect("write the report");
    let key = |line: &str| {
        let width = if line.starts_with("security | ") { 2 } else { 1 };
        line.split(" | ").take(width).collect::<Vec<_>>().join(" | ")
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
