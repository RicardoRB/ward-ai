//! Every C# rule over the pinned corpora, against the committed counts.
#[path = "../../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
#[path = "../../../ward-analysis-engine/tests/support/target_gate.rs"]
mod target_gate;
use precision::{changed, found_places, label_problems, limit, read_corpus, rule_line};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_engine::domain::rule::{ProjectFiles, is_wanted};
use ward_lang_csharp::domain::types::{ProjectFlag, ProjectFlags, ProjectSettings};
use super::common::{repository, rules, engine};
use super::project::with_project_types;

/// The folders of each corpus whose project files write `<Nullable>enable</Nullable>` themselves or through a
/// `Directory.Build.props`; every other file builds with the nullable context off.
pub fn nullable_folders(corpus: &str) -> Vec<&'static str> {
    match corpus {
        "newtonsoft-json" => vec!["Src/Newtonsoft.Json", "Src/Newtonsoft.Json.FuzzTests"],
        "eshop" => ["tests/Application.UnitTests", "tests/Webhooks.FunctionalTests", "tests/eShop.AppHost.UnitTests", "tests/Basket.FunctionalTests", "tests/ClientApp.UnitTests", "src/HybridApp", "src/WebAppComponents", "src/eShop.AppHost", "src/WebApp", "src/WebhookClient", "src/eShop.ServiceDefaults", "src/Catalog.API"].to_vec(),
        "clean-architecture" => vec![""],
        _ => Vec::new(),
    }
}

/// The projects of a corpus: one that targets .NET 8 for every file, and one for each folder that enables the nullable context.
pub fn corpus_settings(corpus: &str) -> Vec<ProjectSettings> {
    let base = ProjectSettings { target_frameworks: vec!["net8.0".to_owned()], sdk: Some("Microsoft.NET.Sdk".to_owned()), flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, true), ..ProjectSettings::default() };
    let nullable = nullable_folders(corpus).into_iter().map(|folder| ProjectSettings { directory: [corpus, folder].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("/"), nullable: Some("enable".to_owned()), ..base.clone() });
    let nullable: Vec<ProjectSettings> = nullable.collect();
    std::iter::once(base).chain(nullable).collect()
}

/// The files of a corpus as the gate gives them to a project check, named as its units are.
pub fn corpus_files(corpus: &str, root: &Path, supports: &[FrontendSupport]) -> ProjectFiles {
    let wanted = supports.iter().flat_map(|support| support.manifests().iter().cloned()).collect();
    let mut texts = std::collections::BTreeMap::new();
    let mut existing = std::collections::BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).expect("corpus folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let name = format!("{corpus}/{}", path.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/"));
            if is_wanted(&wanted, &name)
                && let Ok(text) = fs::read_to_string(&path)
            {
                texts.insert(name.clone(), text);
            }
            existing.insert(name);
        }
    }
    ProjectFiles::with_existing(texts, existing)
}

/// The rules whose findings, or some of them, depend on the project having the version with what they
/// suggest. One .NET 8 project for every file would answer that for them, so they read what the real
/// project files say.
const DECIDED_BY_PROJECT: [&str; 10] = [
    "ward:csharp/null-guard-throw-helper",
    "ward:csharp/primary-constructor-preferred",
    "ward:csharp/unbound-generic-in-nameof",
    "ward:csharp/single-character-string-argument",
    "ward:csharp/utf8-string-literal",
    "ward:csharp/file-scoped-namespace",
    "ward:csharp/index-from-end",
    "ward:csharp/zero-length-array-allocation",
    "ward:csharp/out-of-range-guard-throw-helper",
    "ward:csharp/enum-generic-overload",
];

/// The frameworks and the `LangVersion` that the check of `ward check` reads for each corpus: every
/// library of Newtonsoft.Json sets its frameworks under a condition, which is not read, and C# 9;
/// Clean Architecture builds `net11.0` with `latest`, which names no version.
fn real_settings(corpus: &str) -> Vec<ProjectSettings> {
    let (frameworks, lang): (&[&str], Option<&str>) = match corpus {
        "newtonsoft-json" => (&[], Some("9.0")),
        "eshop" => (&["net11.0"], None),
        "clean-architecture" => (&["net11.0"], Some("latest")),
        _ => (&["net8.0"], None),
    };
    corpus_settings(corpus).into_iter().map(|project| ProjectSettings { target_frameworks: frameworks.iter().map(|f| (*f).to_owned()).collect(), lang_version: lang.map(str::to_owned), ..project }).collect()
}

/// The `.cs` files below `root`, as units named `<corpus>/<path from root>`.
pub fn corpus_units(corpus: &str, root: &Path) -> Vec<SourceUnit> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).expect("corpus folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "cs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
        .iter()
        .filter_map(|file| {
            let name = format!("{corpus}/{}", file.strip_prefix(root).expect("below root").to_string_lossy().replace('\\', "/"));
            let text = fs::read_to_string(file).expect("utf-8 source");
            (!is_generated_source(&name, &text)).then(|| SourceUnit::new(&name, AnalysisLanguage::CSharp, &text).expect("unit"))
        })
        .collect()
}

/// Every C# rule over the pinned corpora gives the committed counts.
///
/// The corpora are eShop, Newtonsoft.Json, Clean Architecture and FluentValidation; the counts are the
/// per-rule counts (distinct lines) and file counts of `benchmark/csharp-corpus-report.txt`. Skipped
/// unless `WARD_CORPUS_CSHARP` is set; the sources sit in `target/corpus/out/csharp` of the
/// repository, filled by `testdata/corpus/fetch-corpora.sh`:
///
/// ```text
/// WARD_CORPUS_CSHARP=1 cargo test --release -p ward-lang-csharp --test csharp_fixtures corpora
/// ```
#[test]
pub fn the_corpora_give_the_committed_counts() {
    if std::env::var_os("WARD_CORPUS_CSHARP").is_none() {
        return;
    }
    let report = fs::read_to_string(
        repository().join("testdata/benchmark/csharp-corpus-report.txt"),
    )
    .expect("report");
    let projects = [
        ("newtonsoft-json", "Newtonsoft.Json-13.0.4"),
        ("eshop", "eShop-ab10e4c68fd26369578ebfb3fd1ccf3b867d0444"),
        ("clean-architecture", "CleanArchitecture-12.0.1"),
        ("fluentvalidation", "FluentValidation-12.2.0"),
    ];
    let engine = engine();
    let rules = limit(rules());
    let (decided, others): (Vec<_>, Vec<_>) = rules.iter().cloned().partition(|rule| DECIDED_BY_PROJECT.contains(&rule.id()));
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    let mut findings = Vec::new();
    for (name, folder) in projects {
        let units = corpus_units(name, &repository().join("target/corpus/out/csharp").join(folder));
        let supports = with_project_types(&engine.1, &units, corpus_settings(name));
        let result = engine.0.run(&units, &supports, &others);
        // `CorpusRun` calls `run` only, so the clone detector of `duplicate-code` reports nothing.
        assert!(result.execution_errors().is_empty(), "{name}: {:?}", result.execution_errors());
        assert!(result.not_run().is_empty(), "{name}: {:?}", result.not_run());
        let mut found = result.findings().to_vec();
        let root = repository().join("target/corpus/out/csharp").join(folder);
        found.extend(engine.0.run_project_with_files(&units, &supports, &others, &corpus_files(name, &root, &engine.1)));
        let real = with_project_types(&engine.1, &units, real_settings(name));
        let by_project = engine.0.run(&units, &real, &decided);
        assert!(by_project.execution_errors().is_empty(), "{name}: {:?}", by_project.execution_errors());
        assert!(by_project.not_run().is_empty(), "{name}: {:?}", by_project.not_run());
        found.extend(by_project.findings().iter().filter(|f| f.rule_id() != "syntax").cloned());
        let syntax = found.iter().filter(|f| f.rule_id() == "syntax").count();
        lines.push(format!("{name} | files {} | not analysed {syntax}", units.len()));
        let gated = target_gate::gated(found, &rules, vec![(format!("{name}/"), repository().join("target/corpus/out/csharp").join(folder))]);
        findings.extend(gated.iter().cloned());
        // As `CorpusRun`: one finding per rule and line.
        let places: std::collections::BTreeSet<(&str, &str, usize)> = gated
            .iter()
            .map(|f| (f.rule_id(), f.file().unwrap_or(""), f.line().unwrap_or(0)))
            .collect();
        for (rule, _, _) in places {
            *counts.entry(rule.to_owned()).or_default() += 1;
        }
    }
    let (labels, approximations) = read_corpus(&repository().join("testdata/benchmark"), "csharp-corpus");
    let (places, low) = found_places(&findings);
    rules.iter().for_each(|rule| eprintln!("{}", rule_line(rule, &places, &low, &labels)));
    let unmet = label_problems(&rules, &places, &low, &labels, &approximations, |_| true);
    assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    for rule in &rules {
        lines.push(format!("{} | findings {}", rule.id(), counts.get(rule.id()).copied().unwrap_or(0)));
    }
    let committed: Vec<String> = report
        .lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("rules "))
        .map(|line| line.split(" | labelled").next().unwrap_or(line).to_owned())
        .collect();
    let mut ours = lines;
    ours[4..].sort();
    if changed().is_some() {
        // A limited run compares only the rows of its rules.
        let rows: Vec<String> = ours.split_off(4);
        let committed: Vec<String> = committed.into_iter().filter(|line| rows.iter().any(|row| row.split(" | ").next() == line.split(" | ").next())).collect();
        assert_eq!(rows, committed);
        return;
    }
    assert_eq!(ours, committed);
}
