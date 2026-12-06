//! The Java rules of the `strict` preset and every Java security rule over the six pinned corpora
//! (Commons Lang, PetClinic, Spring Data Examples, RuoYi, mall and eladmin), compared with the
//! committed per-rule counts of `ward-cli/src/test/resources/benchmark/java-corpus-report.txt`, as
//! `JavaCorpusSmokeTest` runs them: one run over every file, no type facts (the rules that need
//! them are listed as not run), each finding counted once per line. The report holds the totals of
//! all six projects, so the test runs all six; it compares every line but the `#` header.
//! It also fails when a file is left without analysis, when a label names no finding, when a rule
//! has fewer than 3 labels (or fewer than its findings) and when a finding labelled fp is not
//! listed with an open issue in `java-corpus-approximations.txt`.
//!
//! Skipped unless `WARD_CORPUS_JAVA` is set. The sources sit in the folder `target/corpus/out/java`
//! of the repository (see `ward-frontend/tests/java_corpus.rs`):
//!
//! ```text
//! WARD_CORPUS_JAVA=1 cargo test --release -p ward-lang-jvm --test java_corpus -- --nocapture
//! ```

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
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::infrastructure::support::java_support;

const SECURITY: &str = "security";
const SYNTAX: &str = "syntax";
const DIFFERENTIAL: [&str; 7] = ["ruoyi", "mall", "eladmin", "ktor-samples", "fastapi-template", "nest", "vapor"];
const SAMPLE: usize = 3;
const LABELS: [&str; 3] = ["tp", "fp", "un"];
/// Rules added after the committed report was written (the Java commit that added them did not
/// regenerate it): the report does not list them, so the test leaves them out of the comparison.
const NOT_IN_REPORT: [&str; 1] = ["ward:java/inverted-length-guard"];
const BENCHMARK: &str = "ward-cli/src/test/resources/benchmark";
/// The report name of each project and the folder its archive extracts to, in report order.
const CORPORA: [(&str, &str); 6] = [
    ("commons-lang", "commons-lang-rel-commons-lang-3.22.0"),
    ("spring-petclinic", "spring-petclinic-500158f732419217507c7656904b8e6aa1bcc0d6"),
    ("spring-data-examples", "spring-data-examples-7747029e6157cb780862826b6ae87c88d7a4df3c"),
    ("ruoyi", "RuoYi-4.8.3"),
    ("mall", "mall-1.0.3"),
    ("eladmin", "eladmin-2.7"),
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    let list = repository()
        .join("ward-lang-jvm/src/main/java/dev/ward/analysis/application/jvm/JvmRuleFiles.java");
    let text = fs::read_to_string(list).expect("the rule file list");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|line| line.split('"').next())
        .filter(|name| !name.contains("/kotlin/") && !name.starts_with("rules/modifiers/"))
        .map(|name| repository().join("ward-lang-jvm/src/main/resources").join(name))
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

/// An engine over the Java frontend and its control flow, without type facts.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let path = repository().join("ward-lang-jvm/src/main/resources/rules/modifiers/java.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table("java.toml", &text).expect("modifier table");
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(JavaModifiers(table)));
    (RuleEngine::new(Arc::new(matcher)), vec![java_support(Arc::new(JavaFrontend))])
}

/// `WARD_CORPUS_RULE=a,b` runs only the rules with those ids and prints each of their findings
/// (`rule | file:line:column | message`) with the errors of the run, and skips the comparison.
fn only(rules: Vec<RuleDefinition>) -> Vec<RuleDefinition> {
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
                    SourceUnit::new(format!("{name}/{relative}"), AnalysisLanguage::Java, text).expect("unit")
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

fn labels() -> BTreeMap<Place, String> {
    rows(&benchmark("java-corpus-labels.txt"))
        .into_iter()
        .filter(|row| row.len() >= SAMPLE)
        .map(|row| ((row[0].clone(), row[1].clone()), row[2].clone()))
        .collect()
}

/// The places an approximation lists with a reason and an issue number.
fn approximated() -> BTreeSet<Place> {
    rows(&benchmark("java-corpus-approximations.txt"))
        .into_iter()
        .filter(|row| row.len() == 4 && row[3].split('#').skip(1).any(|n| n.starts_with(|c: char| c.is_ascii_digit())))
        .map(|row| (row[0].clone(), row[1].clone()))
        .collect()
}

fn rule_line(rule: &RuleDefinition, found: &BTreeSet<Place>, labels: &BTreeMap<Place, String>) -> String {
    let places: Vec<&Place> = found.iter().filter(|place| place.0 == rule.id()).collect();
    let count = |label: &str| places.iter().filter(|place| labels.get(**place).is_some_and(|l| l == label)).count();
    let [tp, fp, un] = LABELS.map(count);
    format!("{} | findings {} | labelled {} | tp {tp} | fp {fp} | un {un}", rule.id(), places.len(), tp + fp + un)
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
    let found: BTreeSet<Place> = result
        .findings()
        .iter()
        .chain(&project)
        .map(|f| (f.rule_id().to_owned(), format!("{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0))))
        .collect();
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
    let labels = labels();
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
        if not_run.contains(rule.id()) { format!("{} | not run", rule.id()) } else { rule_line(rule, &found, &labels) }
    }));
    let committed: Vec<String> =
        benchmark("java-corpus-report.txt").lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect();
    fs::write(repository().join("target/java-corpus-report.txt"), report.join("\n") + "\n").expect("write the report");
    let key = |line: &str| line.split(" | ").next().unwrap_or_default().to_owned();
    let theirs: BTreeMap<String, &String> = committed.iter().map(|line| (key(line), line)).collect();
    let differing: Vec<String> = report
        .iter()
        .filter(|ours| theirs.get(&key(ours)).is_none_or(|committed| committed != ours))
        .map(|ours| format!("ours {ours} | committed {}", theirs.get(&key(ours)).map_or("-", |line| line.as_str())))
        .collect();
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    let without_finding: Vec<&Place> = labels.keys().filter(|place| !found.contains(*place)).collect();
    let security: BTreeSet<&str> =
        rules.iter().filter(|rule| rule.category() == "security").map(RuleDefinition::id).collect();
    // A finding of another rule in a differential project needs no label: its report shows a human the change.
    let sampled: Vec<&Place> = found
        .iter()
        .filter(|place| {
            security.contains(place.0.as_str()) || !DIFFERENTIAL.iter().any(|project| place.1.starts_with(&format!("{project}/")))
        })
        .collect();
    let under_labelled: Vec<&str> = rules
        .iter()
        .map(RuleDefinition::id)
        .filter(|id| {
            let labelled = labels.keys().filter(|place| place.0 == *id).count();
            labelled < SAMPLE.min(sampled.iter().filter(|place| place.0 == *id).count())
        })
        .collect();
    let listed = approximated();
    let unlisted: Vec<&Place> =
        found.iter().filter(|place| labels.get(*place).is_some_and(|l| l == "fp") && !listed.contains(*place)).collect();
    assert!(failed.is_empty(), "files left without analysis: {failed:?}");
    assert!(without_finding.is_empty(), "labels without a finding: {without_finding:?}");
    assert!(under_labelled.is_empty(), "rules with too few labels: {under_labelled:?}");
    assert!(unlisted.is_empty(), "false positives without an approximation with a reason and an open issue: {unlisted:?}");
    assert!(differing.is_empty() && report.len() == committed.len(), "{} report lines differ: {differing:?}", differing.len());
}
