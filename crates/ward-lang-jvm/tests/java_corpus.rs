//! The Java rules of the `strict` preset and every Java security rule over the eight pinned corpora
//! (Commons Lang, PetClinic, Spring Data Examples, RuoYi, mall, eladmin, jsoup and PetClinic Microservices), compared with the
//! committed per-rule counts of `testdata/benchmark/java-corpus-report.txt`, as
//! `JavaCorpusSmokeTest` runs them: one run over every file (the rules that need
//! them run over the native type facts of the JDK classes, as the gate gives them without a `java-classpath`; without a JDK they are listed as not run), each finding counted once per line. The report holds the totals of
//! all eight projects, so the test runs all eight; it compares every line but the `#` header.
//! It also fails when a file is left without analysis, when a label names no finding, when a finding of the
//! seeded sample of 20 per rule has no label, when a label has no reason, when a finding labelled fp is
//! not listed in `java-corpus-approximations.txt` and when a rule is below its precision minimum
//! (`tests/support/precision.rs` of `ward-analysis-engine`).
//!
//! Skipped unless `WARD_CORPUS_JAVA` is set. The sources sit in the folder `target/corpus/out/java`
//! of the repository (see `ward-frontend/tests/java_corpus.rs`):
//!
//! ```text
//! WARD_CORPUS_JAVA=1 cargo test --release -p ward-lang-jvm --test java_corpus -- --nocapture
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
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::jdk_for_release;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::infrastructure::support::java_support;
use ward_lang_jvm::application::JVM_RULE_FILES;

const SECURITY: &str = "security";
const SYNTAX: &str = "syntax";
const DIFFERENTIAL: [&str; 7] = ["ruoyi", "mall", "eladmin", "ktor-samples", "fastapi-template", "nest", "vapor"];
/// Rules added after the committed report was written (the Java commit that added them did not
/// regenerate it): the report does not list them, so the test leaves them out of the comparison.
const NOT_IN_REPORT: [&str; 1] = ["ward:java/inverted-length-guard"];
const BENCHMARK: &str = "testdata/benchmark";
/// The report name of each project and the folder its archive extracts to, in report order.
const CORPORA: [(&str, &str); 8] = [
    ("commons-lang", "commons-lang-rel-commons-lang-3.22.0"),
    ("spring-petclinic", "spring-petclinic-500158f732419217507c7656904b8e6aa1bcc0d6"),
    ("spring-data-examples", "spring-data-examples-7747029e6157cb780862826b6ae87c88d7a4df3c"),
    ("ruoyi", "RuoYi-4.8.3"),
    ("mall", "mall-1.0.3"),
    ("eladmin", "eladmin-2.7"),
    ("jsoup", "jsoup-jsoup-1.24.1"),
    ("spring-petclinic-microservices", "spring-petclinic-microservices-4.2.0"),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    JVM_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !name.contains("/kotlin/") && !name.starts_with("rules/modifiers/"))
        .map(|name| repository().join("crates/ward-lang-jvm/resources").join(name))
        .collect()
}

/// The Java rules of the strict preset and the Java security rules, in id order.
fn selected() -> Vec<RuleDefinition> {
    let mut chosen: Vec<_> = rule_files()
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::Java))
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .filter(|rule| !NOT_IN_REPORT.contains(&rule.id()))
        .collect();
    chosen.sort_by(|a, b| a.id().cmp(b.id()));
    chosen
}

struct JavaModifiers(ModifierTable);

impl ModifierTables for JavaModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

/// An engine over the Java frontend and its control flow. As the gate does for a project with no
/// `java-classpath`, it gives the frontend the native type facts over the JDK classes; the corpora
/// hold no build output, so no library jars are known and the release is the JDK's own.
/// Without a JDK there are no facts and the rules that need them are not run.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("crates/ward-lang-jvm/resources/rules/modifiers/java.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table("java.toml", &text).expect("modifier table");
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(JavaModifiers(table)));
    let support = java_support(Arc::new(JavaFrontend));
    let support = match jdk_for_release(None) {
        Some(jdk) => support.with_type_facts(Arc::new(JavaTypeFacts::new(jdk, Arc::new(KotlinFrontend)))),
        None => support,
    };
    (RuleEngine::new(Arc::new(matcher)), vec![support])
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
        } else if path.extension().is_some_and(|ext| ext == "java") {
            files.push(path);
        }
    }
}

/// The sources of every corpus, each named `<corpus>/<path in the archive>`.
fn sources(base: &Path) -> Vec<SourceUnit> {
    let only_project = std::env::var("WARD_CORPUS_PROJECT").ok();
    CORPORA
        .iter()
        .filter(|(name, _)| only_project.as_deref().is_none_or(|wanted| wanted == *name))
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
                    (!is_generated_source(&path, &text)).then(|| SourceUnit::new(path, AnalysisLanguage::Java, text).expect("unit"))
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
    if std::env::var_os("WARD_CORPUS_JAVA").is_none() {
        return;
    }
    let rules = selected();
    let committed_ids: BTreeSet<String> =
        benchmark("java-corpus-report.txt").lines().filter_map(|l| l.strip_prefix("ward:")).filter_map(|l| l.split(" | ").next()).map(|id| format!("ward:{id}")).collect();
    let ours: BTreeSet<String> = rules.iter().map(|rule| rule.id().to_owned()).collect();
    let (absent, extra): (Vec<_>, Vec<_>) = (committed_ids.difference(&ours).collect(), ours.difference(&committed_ids).collect());
    eprintln!("rules absent from the Rust catalog: {absent:?}\nrules the report does not list: {extra:?}");
    if std::env::var("WARD_CORPUS_JAVA").is_ok_and(|v| v == "ids") {
        return;
    }
    let start = Instant::now();
    let rules = only(rules);
    let units = sources(&repository().join("target/corpus/out/java"));
    let (runner, frontends) = engine();
    // Without facts a rule that reads types reports nothing, which says nothing about the rule.
    // Its row is `not run`, as the header says.
    let has_facts = frontends.iter().all(|support| support.type_facts().is_some());
    let typed: BTreeSet<String> = rules.iter().filter(|rule| !has_facts && rule.capability() == RuleCapability::Types).map(|rule| rule.id().to_owned()).collect();
    let runnable: Vec<RuleDefinition> = rules.iter().filter(|rule| !typed.contains(rule.id())).cloned().collect();
    let result = runner.run(&units, &frontends, &runnable);
    let project = runner.run_project(&units, &frontends, &runnable);
    eprintln!("run: {} files, {:.1}s", units.len(), start.elapsed().as_secs_f64());
    let errors: BTreeSet<String> =
        result.execution_errors().iter().filter_map(|e| Some(format!("{} | {}", e.rule_id.as_ref()?, e.reason))).collect();
    errors.iter().for_each(|error| eprintln!("  rule error: {error}"));
    if std::env::var_os("WARD_CORPUS_PROJECT").is_some() {
        // One project: the findings per rule and certainty, no comparison with the report.
        let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
        for f in result.findings().iter().chain(&project) {
            *counts.entry((f.rule_id().to_owned(), f.certainty().key().to_owned())).or_default() += 1;
        }
        let total = counts.values().sum::<usize>();
        let low: usize = counts.iter().filter(|((_, certainty), _)| certainty == "low").map(|(_, n)| n).sum();
        eprintln!("PROJECT findings {total} | low {low} | rules with a finding {}", counts.keys().map(|k| &k.0).collect::<BTreeSet<_>>().len());
        let mut top: Vec<_> = counts.iter().collect();
        top.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        top.iter().take(8).for_each(|((rule, certainty), n)| eprintln!("PROJECT {n} {rule} {certainty}"));
        return;
    }
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        for f in result.findings().iter().chain(&project) {
            eprintln!("FINDING {} | {}:{}:{} | {}", f.rule_id(), f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0), f.message());
        }
        return;
    }
    let gated = target_gate::gated(result.findings().iter().chain(&project).cloned().collect(), &runnable, CORPORA.iter().map(|(name, folder)| (format!("{name}/"), repository().join("target/corpus/out/java").join(folder))).collect());
    let (found, low) = found_places(gated.iter());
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
    let (labels, approximations) = read_corpus(&repository().join(BENCHMARK), "java-corpus");
    let not_run: BTreeSet<&str> = typed.iter().map(String::as_str).collect();
    // The places of the run, for the one who labels them: `rule | file:line | low or high`.
    let dump: Vec<String> = found.iter().map(|place| format!("{} | {} | {}", place.0, place.1, if low.contains(place) { "low" } else { "high" })).collect();
    fs::write(repository().join("target/java-corpus-findings.txt"), dump.join("\n") + "\n").expect("write the findings");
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
        benchmark("java-corpus-report.txt").lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
    fs::write(repository().join("target/java-corpus-report.txt"), report.join("\n") + "\n").expect("write the report");
    let key = |line: &str| line.split(" | findings").next().unwrap_or_default().to_owned();
    let theirs: BTreeMap<String, &String> = committed.iter().map(|line| (key(line), line)).collect();
    let differing: Vec<String> = report
        .iter()
        .filter(|ours| theirs.get(&key(ours)).is_none_or(|committed| committed != ours))
        .map(|ours| format!("ours {ours} | committed {}", theirs.get(&key(ours)).map_or("-", |line| line.as_str())))
        .collect();
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    // A finding of another rule in a differential project needs no label: its report shows a human the change.
    let security: BTreeSet<&str> = rules.iter().filter(|rule| rule.category() == SECURITY).map(RuleDefinition::id).collect();
    let unmet = label_problems(&rules, &found, &low, &labels, &approximations, |place| {
        security.contains(place.0.as_str())
            || !DIFFERENTIAL.iter().any(|project| place.1.starts_with(&format!("{project}/")))
    });
    assert!(failed.is_empty(), "files left without analysis: {failed:?}");
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    assert!(differing.is_empty() && (partial || report.len() == committed.len()), "{} report lines differ: {differing:?}", differing.len());
}
