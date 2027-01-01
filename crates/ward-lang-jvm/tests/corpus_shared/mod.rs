//! What the Java and Kotlin corpus tests share: the sources of the pinned projects, the engine
//! over a modifier table, and the comparison of a run with the committed report.

#[path = "../../../ward-analysis-engine/tests/support/precision.rs"]
pub mod precision;
#[path = "../../../ward-analysis-engine/tests/support/report_rows.rs"]
mod report_rows;
#[path = "../../../ward-analysis-engine/tests/support/report_compare.rs"]
mod report_compare;
#[path = "../../../ward-analysis-engine/tests/support/target_gate.rs"]
mod target_gate;

use precision::{Place, changed, found_places, label_problems, limit, read_corpus, rule_line};
use report_compare::{committed_rows, differing_rows};
use report_rows::rule_rows;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::port::WorkLimit;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{
    CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, ModifierTables, RuleEngine,
    RuleFile, parse_modifier_table,
};
use ward_analysis_engine::domain::check::{ModifierTable, is_generated_source};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset, RuleRunResult};

pub const SECURITY: &str = "security";
const SYNTAX: &str = "syntax";
const BENCHMARK: &str = "testdata/benchmark";

/// One language's corpora: what the test is called, where the sources sit and what they are.
pub struct Corpus {
    /// The variable that turns the test on, as `WARD_CORPUS_JAVA`.
    pub variable: &'static str,
    pub language: AnalysisLanguage,
    /// The folder of `target/corpus/out` and the prefix of the report files: `java`, `kotlin`.
    pub name: &'static str,
    pub extension: &'static str,
    /// The report name of each project and the folder its archive extracts to, in report order.
    pub projects: &'static [(&'static str, &'static str)],
}

/// What a run found, to compare with the committed report.
pub struct Outcome<'a> {
    pub units: &'a [SourceUnit],
    pub rules: &'a [RuleDefinition],
    pub failed: &'a BTreeSet<String>,
    pub not_run: &'a BTreeSet<String>,
    pub gated: &'a [AnalysisFinding],
}

struct Modifiers(ModifierTable);

impl ModifierTables for Modifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn benchmark(name: &str) -> String {
    fs::read_to_string(repository().join(BENCHMARK).join(name)).unwrap_or_default()
}

/// An engine over the rule providers and the modifier table `file` of the JVM rules.
pub fn engine_over(providers: Vec<Box<dyn CheckProvider>>, file: &str) -> RuleEngine {
    let path = repository().join("crates/ward-lang-jvm/resources/rules/modifiers").join(file);
    let text = fs::read_to_string(path).expect("the modifier table");
    let table = parse_modifier_table(file, &text).expect("modifier table");
    let registry = CheckRegistry::new(providers).expect("registry");
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(Modifiers(table)));
    RuleEngine::new(Arc::new(matcher))
}

/// `WARD_JOBS` threads, or one per core.
fn work_limit() -> Arc<WorkLimit> {
    let threads = std::env::var("WARD_JOBS").ok().and_then(|jobs| jobs.parse().ok());
    let cores = || std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    Arc::new(WorkLimit::new(threads.unwrap_or_else(cores)).expect("at least one thread"))
}

/// The project of a source path: its first folder.
fn project_of(unit: &SourceUnit) -> &str {
    unit.path().split('/').next().unwrap_or_default()
}

/// What the runs of all projects found.
#[derive(Default)]
pub struct ProjectRuns {
    pub findings: Vec<AnalysisFinding>,
    pub failed: BTreeSet<String>,
    /// The ids of the rules no project could run.
    pub not_run: BTreeSet<String>,
}

/// Runs `rules` over `units` one project at a time, as the `ward` gate runs one project: the
/// frontend knows the files of that project alone, both its `units` and its files of the other JVM
/// language in `others`, so no project sees the classes of another.
pub fn run_by_project(
    runner: &RuleEngine,
    support: &FrontendSupport,
    units: &[SourceUnit],
    others: &[SourceUnit],
    rules: &[RuleDefinition],
) -> ProjectRuns {
    let limit = work_limit();
    let runner = runner.clone().with_work_limit(Arc::clone(&limit));
    let mut runs = ProjectRuns::default();
    let mut errors = BTreeSet::new();
    for own in units.chunk_by(|a, b| project_of(a) == project_of(b)) {
        let name = project_of(&own[0]);
        let start = Instant::now();
        let known: Vec<SourceUnit> = own.iter().chain(others.iter().filter(|unit| project_of(unit) == name)).cloned().collect();
        let frontends = [support.for_units(&known, &BTreeMap::new(), &limit)];
        let indexed = start.elapsed().as_secs_f64();
        let result = runner.run(own, &frontends, rules);
        let ran = start.elapsed().as_secs_f64();
        let project = runner.run_project(own, &frontends, rules);
        eprintln!(
            "run: {name} | {} files | index {indexed:.1}s | rules {:.1}s | project rules {:.1}s",
            own.len(),
            ran - indexed,
            start.elapsed().as_secs_f64() - ran
        );
        runs.failed.extend(failed_files(&result));
        runs.not_run.extend(result.not_run().iter().map(|rule| rule.rule_id.clone()));
        errors.extend(rule_errors(&result));
        runs.findings.extend(result.findings().iter().cloned().chain(project));
        runs.findings.extend(runner.run_duplicates(own, &frontends, rules));
    }
    errors.iter().for_each(|error| eprintln!("  rule error: {error}"));
    runs
}

/// `WARD_CORPUS_RULE=a,b` runs only the rules with those ids and prints each of their findings
/// (`rule | file:line:column | message`) with the errors of the run, and skips the comparison.
pub fn only(rules: Vec<RuleDefinition>) -> Vec<RuleDefinition> {
    let rules = limit(rules);
    let Ok(wanted) = std::env::var("WARD_CORPUS_RULE") else {
        return rules;
    };
    rules.into_iter().filter(|rule| wanted.split(',').any(|id| id == rule.id())).collect()
}

fn collect(dir: &Path, extension: &str, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, extension, files);
        } else if path.extension().is_some_and(|ext| ext == extension) {
            files.push(path);
        }
    }
}

impl Corpus {
    fn out(&self) -> PathBuf {
        repository().join("target/corpus/out").join(self.name)
    }

    fn report(&self) -> String {
        format!("{}-corpus", self.name)
    }

    /// The rules of the files `files` that are for this language, of the strict preset or security,
    /// that `keep` accepts, in id order.
    pub fn selected(&self, files: &[PathBuf], keep: impl Fn(&RuleDefinition) -> bool) -> Vec<RuleDefinition> {
        let mut chosen: Vec<_> = files
            .iter()
            .flat_map(|file| {
                let text = fs::read_to_string(file).expect("rule file");
                RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
            })
            .filter(|rule| rule.languages().contains(&self.language))
            .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
            .filter(|rule| keep(rule))
            .collect();
        chosen.sort_by(|a, b| a.id().cmp(b.id()));
        chosen
    }

    /// The sources of every project (of `only_project` when it names one), each named
    /// `<project>/<path in the archive>`.
    pub fn sources(&self, only_project: Option<&str>) -> Vec<SourceUnit> {
        self.sources_of(self.language, self.extension, only_project)
    }

    /// The same for the files of another language, which the type facts of a mixed project read.
    pub fn sources_of(&self, language: AnalysisLanguage, extension: &str, only_project: Option<&str>) -> Vec<SourceUnit> {
        let base = self.out();
        self.projects
            .iter()
            .filter(|(name, _)| only_project.is_none_or(|wanted| wanted == *name))
            .flat_map(|(name, folder)| {
                let root = base.join(folder);
                let mut files = Vec::new();
                collect(&root, extension, &mut files);
                files.sort();
                files
                    .into_iter()
                    .filter_map(|file| {
                        let relative = file.strip_prefix(&root).expect("below root").to_string_lossy().replace('\\', "/");
                        let text = fs::read_to_string(&file).expect("utf-8 source");
                        let path = format!("{name}/{relative}");
                        (!is_generated_source(&path, &text)).then(|| SourceUnit::new(path, language, text).expect("unit"))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Says which rules the committed report and the catalog list alone; true when
    /// `<variable>=ids` asks to stop there.
    pub fn announce_ids(&self, rules: &[RuleDefinition]) -> bool {
        let committed_ids: BTreeSet<String> = benchmark(&format!("{}-report.txt", self.report()))
            .lines()
            .filter_map(|l| l.strip_prefix("ward:"))
            .filter_map(|l| l.split(" | ").next())
            .map(|id| format!("ward:{id}"))
            .collect();
        let ours: BTreeSet<String> = rules.iter().map(|rule| rule.id().to_owned()).collect();
        let (absent, extra): (Vec<_>, Vec<_>) = (committed_ids.difference(&ours).collect(), ours.difference(&committed_ids).collect());
        eprintln!("rules absent from the Rust catalog: {absent:?}\nrules the report does not list: {extra:?}");
        std::env::var(self.variable).is_ok_and(|v| v == "ids")
    }

    /// Writes `rule | file:line | low or high` of every place for the one who labels them.
    pub fn dump_places(&self, found: &BTreeSet<Place>, low: &BTreeSet<Place>) {
        let lines: Vec<String> = found.iter().map(|place| format!("{} | {} | {}", place.0, place.1, if low.contains(place) { "low" } else { "high" })).collect();
        fs::write(repository().join(format!("target/{}-findings.txt", self.name)), lines.join("\n") + "\n").expect("write the findings");
    }

    /// The findings of the rules that apply to the project's target version.
    pub fn gate(&self, findings: Vec<AnalysisFinding>, rules: &[RuleDefinition]) -> Vec<AnalysisFinding> {
        let projects = self.projects.iter().map(|(name, folder)| (format!("{name}/"), self.out().join(folder))).collect();
        target_gate::gated(findings, rules, projects)
    }

    /// Compares the run with the committed report and the labels, failing with what differs.
    /// `key` names the row of a report line; `needs_label` says which findings must be labelled.
    pub fn assert_report(&self, outcome: &Outcome<'_>, key: fn(&str) -> String, needs_label: impl Fn(&Place) -> bool) {
        let Outcome { units, rules, failed, not_run, gated } = outcome;
        let (found, low) = found_places(gated.iter());
        let (labels, approximations) = read_corpus(&repository().join(BENCHMARK), &self.report());
        let mut report: Vec<String> = self
            .projects
            .iter()
            .map(|(name, _)| {
                let prefix = format!("{name}/");
                let files = units.iter().filter(|unit| unit.path().starts_with(&prefix)).count();
                let missed = failed.iter().filter(|path| path.starts_with(&prefix)).count();
                format!("{name} | files {files} | not analysed {missed}")
            })
            .collect();
        report.push(format!("rules {} | not run (need type facts) {} | findings {}", rules.len(), not_run.len(), found.len()));
        report.extend(rules.iter().map(|rule| {
            if not_run.contains(rule.id()) { format!("{} | not run", rule.id()) } else { rule_line(rule, &found, &low, &labels) }
        }));
        // A run limited by `WARD_CORPUS_CHANGED` compares only the rows of its rules.
        let partial = changed().is_some();
        let report = if partial { rule_rows(report) } else { report };
        let committed = committed_rows(&benchmark(&format!("{}-report.txt", self.report())));
        fs::write(repository().join(format!("target/{}-report.txt", self.report())), report.join("\n") + "\n").expect("write the report");
        let differing = differing_rows(&report, &committed, key);
        let unmet = label_problems(rules, &found, &low, &labels, &approximations, needs_label);
        assert!(failed.is_empty(), "files left without analysis: {failed:?}");
        assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
        assert!(differing.is_empty() && (partial || report.len() == committed.len()), "{} report lines differ: {differing:?}", differing.len());
    }
}

/// The files no analysis reached: a unit-wide error or a syntax finding.
fn failed_files(result: &RuleRunResult) -> BTreeSet<String> {
    result
        .execution_errors()
        .iter()
        .filter(|error| error.rule_id.is_none())
        .filter_map(|error| error.path.clone())
        .chain(result.findings().iter().filter(|f| f.rule_id() == SYNTAX).filter_map(|f| f.file().map(str::to_owned)))
        .collect()
}

/// The errors of the rules of a run.
fn rule_errors(result: &RuleRunResult) -> BTreeSet<String> {
    result.execution_errors().iter().filter_map(|e| Some(format!("{} | {}", e.rule_id.as_ref()?, e.reason))).collect()
}

/// Prints each finding of the run as `FINDING rule | file:line:column | message`.
pub fn print_findings(findings: &[AnalysisFinding]) {
    for f in findings {
        eprintln!("FINDING {} | {}:{}:{} | {}", f.rule_id(), f.file().unwrap_or_default(), f.line().unwrap_or(0), f.column().unwrap_or(0), f.message());
    }
}
