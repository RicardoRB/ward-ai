//! The Python rules over the pinned corpora (Healthchecks, CTFd, Flask and httpx), compared with the committed
//! per-rule counts of `testdata/benchmark/*-corpus-report.txt`. Each test is
//! skipped unless `WARD_CORPUS_PYTHON` is set; the sources sit in the fixed folder
//! `target/corpus/out` of the repository, like the other corpus tests. A rule whose check is not registered yet is listed as not run and left out
//! of the comparison; every other rule must report the committed count.

#[path = "../../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
#[path = "../../../ward-analysis-engine/tests/support/target_gate.rs"]
mod target_gate;
use precision::{found_places, label_problems, limit, read_corpus, rule_line};
use super::common::{check_of, dependencies, engine, repository, rules};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_lang_python::application::checks::python_providers;

const PREFIX: &str = "ward:python/";
const SECURITY: &str = "security";

fn selected() -> Vec<RuleDefinition> {
    let mut chosen: Vec<_> = rules()
        .into_iter()
        .filter(|rule| rule.id().starts_with(PREFIX))
        .filter(|rule| rule.category() == SECURITY || RulePreset::Strict.selects(rule))
        .collect();
    if let Ok(only) = std::env::var("WARD_CORPUS_RULES") {
        chosen.retain(|rule| {
            only.split(',')
                .any(|name| rule.id() == format!("{PREFIX}{name}"))
        });
    }
    chosen.sort_by(|left, right| left.id().cmp(right.id()));
    limit(chosen)
}

fn sources(root: &Path, prefix: &str) -> Vec<SourceUnit> {
    let mut files = Vec::new();
    collect(root, &mut files);
    files.sort();
    files
        .iter()
        .filter_map(|file| {
            let name = file.strip_prefix(root).expect("below root");
            let text = fs::read_to_string(file).expect("utf-8 source");
            let path = format!("{prefix}{}", name.to_string_lossy().replace('\\', "/"));
            (!is_generated_source(&path, &text)).then(|| SourceUnit::new(&path, AnalysisLanguage::Python, &text).expect("unit"))
        })
        .collect()
}

/// The template files and compiled-dialect sources of the corpus, which name members of objects.
fn templates(root: &Path) -> BTreeMap<String, String> {
    let mut files = Vec::new();
    collect_with(root, &mut files, &["html", "jinja", "txt", "pyx", "pxd", "pxi"]);
    files
        .iter()
        .filter_map(|file| {
            let name = file
                .strip_prefix(root)
                .ok()?
                .to_string_lossy()
                .replace('\\', "/");
            Some((name, fs::read_to_string(file).ok()?))
        })
        .collect()
}

fn collect(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    collect_with(dir, files, &["py"]);
}

fn collect_with(dir: &Path, files: &mut Vec<std::path::PathBuf>, extensions: &[&str]) {
    for entry in fs::read_dir(dir).expect("directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_with(&path, files, extensions);
        } else if path
            .extension()
            .is_some_and(|ext| extensions.iter().any(|wanted| ext == *wanted))
        {
            files.push(path);
        }
    }
}

/// The committed `findings N` of each rule, and the committed file count.
fn committed(report: &str) -> (usize, BTreeMap<String, usize>) {
    let mut files = 0;
    let mut counts = BTreeMap::new();
    for line in report.lines().filter(|line| !line.starts_with('#')) {
        let mut fields: Vec<_> = line.split(" | ").collect();
        if fields[0] == "security" {
            fields.remove(0);
        }
        if let Some(rest) = fields[0].strip_prefix("files ") {
            files = rest.parse().expect("file count");
        } else if let Some(count) = fields.get(1).and_then(|f| f.strip_prefix("findings ")) {
            counts.insert(fields[0].to_owned(), count.parse().expect("count"));
        }
    }
    (files, counts)
}

/// Rewrites the report from this run: its comment header, the file and finding totals, then one line per rule.
fn write_report(report: &str, old: &str, files: usize, places: &std::collections::BTreeSet<precision::Place>, lines: &[String]) {
    let mut text: String = old.lines().filter(|line| line.starts_with('#')).map(|line| format!("{line}\n")).collect();
    text.push_str(&format!("files {files} | findings {}\n", places.len()));
    lines.iter().for_each(|line| text.push_str(&format!("{line}\n")));
    fs::write(repository().join("testdata/benchmark").join(report), text).expect("report written");
}

type Lines = BTreeMap<String, std::collections::BTreeSet<(String, usize)>>;

/// The file and line of each finding, by rule.
fn finding_lines<'a>(findings: impl Iterator<Item = &'a AnalysisFinding>) -> Lines {
    let mut found = Lines::new();
    for finding in findings {
        found
            .entry(finding.rule_id().to_owned())
            .or_default()
            .insert((
                finding.file().unwrap_or_default().to_owned(),
                finding.line().unwrap_or(0),
            ));
    }
    found
}

/// The rules whose finding count differs from the committed one, and how many match.
fn compare_counts(
    rules: &[RuleDefinition],
    pending: &[&str],
    found: &Lines,
    counts: &BTreeMap<String, usize>,
) -> (Vec<String>, usize) {
    let mut differing = Vec::new();
    let mut matching = 0;
    for rule in rules {
        if pending.contains(&rule.id()) {
            continue;
        }
        let ours = found
            .get(rule.id())
            .map_or(0, std::collections::BTreeSet::len);
        let theirs = counts.get(rule.id()).copied().unwrap_or(0);
        if ours == theirs {
            matching += 1;
        } else {
            differing.push(format!("{} ours {ours} committed {theirs}", rule.id()));
            eprintln!("  at {}: {:?}", rule.id(), found.get(rule.id()));
        }
    }
    (differing, matching)
}

fn verify(folder: &str, report: &str) {
    verify_all(&[("", folder)], report);
}

/// The rules that cannot be compared yet: not compiled, or with a check that is not registered.
fn pending_ids<'r>(rules: &'r [RuleDefinition], uncompiled: &[&str]) -> Vec<&'r str> {
    let known: Vec<String> = CheckRegistry::new(python_providers())
        .expect("registry")
        .names()
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    rules
        .iter()
        .filter(|rule| {
            let check = check_of(rule);
            uncompiled.contains(&rule.id())
                || (!check.is_empty() && check != "forbidden-node" && !known.contains(&check))
        })
        .map(RuleDefinition::id)
        .collect()
}

/// One report over several projects: a project with a name has its files listed as `<name>/<path>`.
fn verify_all(projects: &[(&str, &str)], report: &str) {
    if std::env::var_os("WARD_CORPUS_PYTHON").is_none() {
        return;
    }
    let roots: Vec<_> = projects.iter().map(|(name, folder)| (if name.is_empty() { String::new() } else { format!("{name}/") }, repository().join("target/corpus/out").join(folder))).collect();
    let units: Vec<SourceUnit> = roots.iter().flat_map(|(prefix, root)| sources(root, prefix)).collect();
    let rules = selected();
    let (runner, frontends) = engine(CheckRegistry::new(python_providers()).expect("registry"));
    let result = runner.run(&units, &frontends, &rules);
    let project = runner.run_project(&units, &frontends, &rules);
    // Graph rules (`cyclic-import`) run only in the gate, not in the corpus run that the committed
    // reports come from, so they are left out here; their fixtures and gate tests cover them.
    let symbol_rules: Vec<RuleDefinition> = rules.iter().filter(|rule| rule.id() != "ward:python/cyclic-import").cloned().collect();
    let symbols = runner.run_symbols(
        &units,
        &frontends,
        &dependencies(),
        &symbol_rules,
        &roots.iter().flat_map(|(prefix, root)| templates(root).into_iter().map(move |(name, text)| (format!("{prefix}{name}"), text))).collect(),
    );
    let duplicates = runner.run_duplicates(&units, &frontends, &rules);
    if std::env::var_os("WARD_CORPUS_MESSAGES").is_some() {
        for finding in &symbols {
            eprintln!("  message {}: {}", finding.rule_id(), finding.message());
        }
    }
    let gated = target_gate::gated(result.findings().iter().chain(&project).chain(&symbols).chain(&duplicates).cloned().collect(), &rules, roots.clone());
    let all = || gated.iter();
    let found = finding_lines(all());
    let text = fs::read_to_string(
        repository()
            .join("testdata/benchmark")
            .join(report),
    )
    .expect("report");
    let (files, counts) = committed(&text);
    let not_run: Vec<_> = result
        .not_run()
        .iter()
        .map(|rule| rule.rule_id.as_str())
        .collect();
    // A rule that did not compile has no matcher yet (the measure bodies, the clone detector).
    let uncompiled: Vec<_> = result
        .execution_errors()
        .iter()
        .filter(|error| error.path.is_none())
        .filter_map(|error| error.rule_id.as_deref())
        .collect();
    let pending = pending_ids(&rules, &uncompiled);
    let (differing, matching) = compare_counts(&rules, &pending, &found, &counts);
    eprintln!(
        "{report}: files {} of {files}, rules {} selected, {matching} match, {} differ, {} pending ({} not run by capability)",
        units.len(),
        rules.len(),
        differing.len(),
        pending.len(),
        not_run.len()
    );
    differing
        .iter()
        .for_each(|line| eprintln!("  differs: {line}"));
    pending.iter().for_each(|id| eprintln!("  pending: {id}"));
    result
        .execution_errors()
        .iter()
        .filter(|error| error.path.is_none())
        .for_each(|error| eprintln!("  not compiled: {error:?}"));
    // The labels of a rule that did not run, or of rules left out by `WARD_CORPUS_RULES`, name no finding.
    let (labels, approximations) = read_corpus(&repository().join("testdata/benchmark"), report.trim_end_matches("-report.txt"));
    let (places, low) = found_places(all());
    rules.iter().for_each(|rule| eprintln!("{}", rule_line(rule, &places, &low, &labels)));
    if std::env::var_os("WARD_CORPUS_WRITE").is_some() {
        write_report(report, &text, units.len(), &places, &rules.iter().map(|rule| rule_line(rule, &places, &low, &labels)).collect::<Vec<_>>());
    }
    let unmet = if std::env::var_os("WARD_CORPUS_RULES").is_some() {
        Vec::new()
    } else {
        label_problems(&rules, &places, &low, &labels, &approximations, |_| true)
    };
    assert_eq!(units.len(), files, "files analysed");
    assert!(
        result
            .execution_errors()
            .iter()
            .all(|error| error.path.is_none()),
        "files left without analysis: {:?}",
        result
            .execution_errors()
            .iter()
            .filter(|e| e.path.is_some())
            .take(5)
            .collect::<Vec<_>>()
    );
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    assert!(differing.is_empty(), "rules that differ: {differing:?}");
}

#[test]
fn healthchecks_reports_the_committed_counts() {
    verify("python/healthchecks-5.0.3", "python-corpus-report.txt");
}

#[test]
fn ctfd_reports_the_committed_counts() {
    verify("flask/CTFd-3.8.9", "flask-corpus-report.txt");
}

#[test]
fn flask_and_httpx_report_the_committed_counts() {
    verify_all(&[("flask", "python/flask-3.1.3"), ("httpx", "python/httpx-0.29.0")], "python-libraries-corpus-report.txt");
}
