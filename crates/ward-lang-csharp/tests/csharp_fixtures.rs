//! Every implemented C# rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/csharp/<rule>/`) and reports exactly the positions of
//! `expected.txt`, as `RuleCatalogFixturesTest` checks them on the Java side.

use std::fs;
#[path = "../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;
#[path = "../../ward-analysis-engine/tests/support/target_gate.rs"]
mod target_gate;
use precision::{changed, found_places, label_problems, limit, read_corpus, rule_line};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FixtureTypeFacts, FrontendSupport, ModifierTables, RuleEngine, RuleFile,
    parse_modifier_table,
};
use ward_analysis_engine::domain::check::{ModifierTable, is_generated_source};
use ward_analysis_engine::domain::rule::{OptionValue, RuleCapability, RuleDefinition, apply_options};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::application::checks::csharp_providers;
use ward_lang_csharp::infrastructure::support::csharp_support;
use ward_lang_csharp::application::CSHARP_RULE_FILES;
use ward_lang_csharp::domain::types::{CSharpTypeFacts, ProjectFlag, ProjectFlags, ProjectSettings};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn resources() -> PathBuf {
    repository().join("crates/ward-lang-csharp/resources")
}

fn rules() -> Vec<RuleDefinition> {
    CSHARP_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .flat_map(|name| {
            let file = resources().join(name);
            let text = fs::read_to_string(&file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| rule.languages().contains(&AnalysisLanguage::CSharp))
        .collect()
}

struct CSharpModifiers(ModifierTable);

impl ModifierTables for CSharpModifiers {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        self.0.clone()
    }
}

fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let registry = CheckRegistry::new(csharp_providers()).expect("registry");
    let path = resources().join("rules/modifiers/csharp.toml");
    let text = fs::read_to_string(&path).expect("the modifier table");
    let table = parse_modifier_table("csharp.toml", &text).expect("modifier table");
    let matcher =
        DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(CSharpModifiers(table)));
    let frontend = Arc::new(CSharpFrontend) as Arc<dyn LanguageFrontend>;
    (
        RuleEngine::new(Arc::new(matcher)),
        vec![
            csharp_support(frontend),
        ],
    )
}

fn option_value(value: &Value) -> OptionValue {
    match value {
        Value::Integer(n) => OptionValue::Integer(*n),
        Value::Float(f) => OptionValue::Float(*f),
        Value::Boolean(b) => OptionValue::Boolean(*b),
        Value::Array(items) => OptionValue::List(items.iter().map(option_value).collect()),
        other => OptionValue::Text(other.as_str().unwrap_or_default().to_owned()),
    }
}

fn options_of(directory: &Path, suffix: &str) -> Vec<(String, OptionValue)> {
    let Ok(text) = fs::read_to_string(directory.join(format!("options{suffix}.toml"))) else {
        return Vec::new();
    };
    let table: toml::Table = text.parse().expect("options");
    table.iter().map(|(k, v)| (k.clone(), option_value(v))).collect()
}

/// The project a fixture is built in: `project-<case>.txt` or `project.txt` beside it, with the
/// lines `generate=false|unknown` (the build does not write the assembly attributes, or it is not known), `neutral=1`,
/// `resx=1`, `attributes=System.CLSCompliant,...` (items of the project), `target=net9.0,net8.0`, `lang=13`, `nullable=enable`, `root=Acme` and `folder=Models/Sub` (the
/// folder of the file below the project, which is the folder of the fixtures); else, for a case file
/// named `<case>-net6.cs` or `<case>-net48.cs`, a project that targets that framework; else a project
/// that targets the framework a `net10.txt` or `net8.txt` beside it names; else no project. An `exe.txt` beside it makes the
/// project build an executable.
fn fixture_project(file: &Path) -> Vec<ProjectSettings> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let case = stem.split_once('-').map_or(String::new(), |(_, case)| format!("-{case}"));
    let written = [format!("project{case}.txt"), "project.txt".to_owned()].iter().find_map(|name| fs::read_to_string(file.with_file_name(name)).ok());
    let exe = file.with_file_name("exe.txt").is_file();
    let mut settings = ProjectSettings { sdk: Some("Microsoft.NET.Sdk".to_owned()), flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, true), generate_assembly_info: Some(true), output_type: exe.then(|| "Exe".to_owned()), ..ProjectSettings::default() };
    let Some(written) = written else {
        if let Some(moniker) = framework_of(file) {
            settings.target_frameworks = vec![moniker.to_owned()];
            return vec![settings];
        }
        let Some(moniker) = marked_framework(file) else { return Vec::new() };
        settings.target_frameworks = vec![moniker.to_owned()];
        return vec![settings];
    };
    for (key, value) in written.lines().filter_map(|line| line.split_once('=')) {
        match key.trim() {
            "target" => settings.target_frameworks = value.split(',').map(|v| v.trim().to_owned()).collect(),
            "lang" => settings.lang_version = Some(value.trim().to_owned()),
            "nullable" => settings.nullable = Some(value.trim().to_owned()),
            "root" => settings.root_namespace = Some(value.trim().to_owned()),
            "folder" => {}
            "generate" => settings.generate_assembly_info = value.trim().parse().ok(),
            "neutral" => settings.flags = settings.flags.with(ProjectFlag::NeutralLanguage, true),
            "resx" => settings.flags = settings.flags.with(ProjectFlag::HasResources, true),
            "attributes" => settings.assembly_attributes = value.split(',').map(|v| v.trim().to_owned()).collect(),
            other => panic!("unknown project key {other}"),
        }
    }
    vec![settings]
}

/// The folder below the project that the project file of a fixture gives its file.
fn fixture_folder(file: &Path) -> Option<String> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let case = stem.split_once('-').map_or(String::new(), |(_, case)| format!("-{case}"));
    let written = [format!("project{case}.txt"), "project.txt".to_owned()].iter().find_map(|name| fs::read_to_string(file.with_file_name(name)).ok())?;
    written.lines().filter_map(|line| line.split_once('=')).find(|(key, _)| key.trim() == "folder").map(|(_, value)| value.trim().to_owned())
}

/// The supports with the type facts of the project the units of a run make up.
fn with_project_types(supports: &[FrontendSupport], units: &[SourceUnit], settings: Vec<ProjectSettings>) -> Vec<FrontendSupport> {
    let facts: Arc<dyn TypeFacts> = Arc::new(CSharpTypeFacts::with_settings(settings));
    supports.iter().map(|support| support.clone().with_type_facts(Arc::clone(&facts)).for_units(units, &std::collections::BTreeMap::new(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect()
}

/// The target framework a case file names with a suffix such as `-net6` or `-net48`.
fn framework_of(file: &Path) -> Option<&'static str> {
    let stem = file.file_stem()?.to_string_lossy().into_owned();
    ["net6.0", "net7.0", "net8.0", "net10.0", "net48"].into_iter().find(|moniker| stem.ends_with(&format!("-{}", moniker.trim_end_matches(".0"))))
}

/// The framework a marker file beside the fixture names: `net10.txt` for .NET 10, `net8.txt` for .NET 8.
fn marked_framework(file: &Path) -> Option<&'static str> {
    [("net10.txt", "net10.0"), ("net8.txt", "net8.0")].into_iter().find(|(marker, _)| file.with_file_name(marker).is_file()).map(|(_, moniker)| moniker)
}

/// The frontend with the facts of the `types.json` beside the fixture, when it has one.
fn supports_for(engine: &(RuleEngine, Vec<FrontendSupport>), file: &Path, rule: &RuleDefinition, units: &[SourceUnit]) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    if !types.is_file() {
        if rule.capability() == RuleCapability::Types {
            return with_project_types(&engine.1, units, fixture_project(file));
        }
        return engine.1.clone();
    }
    let json = fs::read_to_string(&types).expect("types.json");
    let facts: Arc<dyn TypeFacts> = Arc::new(FixtureTypeFacts::parse(&json).unwrap_or_else(|e| panic!("{}: {e}", types.display())));
    engine.1.iter().map(|support| support.clone().with_type_facts(Arc::clone(&facts))).collect()
}

fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = file.file_name().expect("name").to_string_lossy().into_owned();
    let name = fixture_folder(file).map_or(name.clone(), |folder| format!("{folder}/{name}"));
    let mut units = vec![SourceUnit::new(&name, AnalysisLanguage::CSharp, &text).expect("unit")];
    units.extend(support_units(file));
    let rules = std::slice::from_ref(rule);
    let supports = supports_for(engine, file, rule, &units);
    let result = engine.0.run(&units, &supports, rules);
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err(format!(
            "not run: {:?} {:?}",
            result.execution_errors(),
            result.not_run()
        ));
    }
    let duplicates = engine.0.run_duplicates(&units, &supports, rules);
    Ok(result
        .findings()
        .iter()
        .chain(duplicates.iter())
        .filter(|f| f.rule_id() == rule.id() && f.file().is_none_or(|path| path == name))
        .map(|f| {
            let low = if f.certainty() == Certainty::Low { ":low" } else { "" };
            format!("{}:{}{low}", f.line().unwrap_or(0), f.column().unwrap_or(0))
        })
        .collect())
}

/// The other files of the project a case is built in: the `.cs` files of `support-<case>/` (or `support/`
/// for the case with no name) beside the fixture. Findings of those files are not compared.
fn support_units(file: &Path) -> Vec<SourceUnit> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let folder = stem.split_once('-').map_or("support".to_owned(), |(_, case)| format!("support-{case}"));
    let Ok(entries) = fs::read_dir(file.with_file_name(&folder)) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "cs")).collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).expect("support file");
            SourceUnit::new(format!("{folder}/{}", path.file_name().and_then(|n| n.to_str()).unwrap_or_default()), AnalysisLanguage::CSharp, &text).expect("unit")
        })
        .collect()
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_prefix("violating-").and_then(|rest| rest.strip_suffix(".cs")).map(str::to_owned))
        .collect();
    found.sort();
    found.insert(0, String::new());
    found
}

fn expected(directory: &Path, suffix: &str) -> Vec<String> {
    fs::read_to_string(directory.join(format!("expected{suffix}.txt")))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// `None` when the case passes, else what differed.
fn run_case(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    directory: &Path,
    case: &str,
) -> Option<String> {
    let suffix = if case.is_empty() { String::new() } else { format!("-{case}") };
    let configured = apply_options(rule, &options_of(directory, &suffix)).expect("options");
    let violating = directory.join(format!("violating{suffix}.cs"));
    match positions(engine, &configured, &violating) {
        Err(reason) => return Some(reason),
        Ok(found) if found != expected(directory, &suffix) => {
            return Some(format!(
                "violating{suffix}: {found:?} != {:?}",
                expected(directory, &suffix)
            ));
        }
        Ok(_) => {}
    }
    let passing = directory.join(format!("passing{suffix}.cs"));
    if !passing.is_file() {
        return None;
    }
    match positions(engine, &configured, &passing) {
        Ok(found) if found.is_empty() => None,
        Ok(found) => Some(format!("passing{suffix}: {found:?}")),
        Err(reason) => Some(reason),
    }
}

#[test]
fn every_csharp_rule_matches_its_fixtures() {
    let engine = engine();
    let mut failures = Vec::new();
    let mut ran = 0;
    for rule in rules() {
        let name = rule.id().strip_prefix("ward:").expect("ward id");
        let directory = repository().join("testdata/rules").join(name);
        assert!(directory.is_dir(), "{} has no fixtures", rule.id());
        ran += 1;
        if let Some(why) = cases(&directory)
            .iter()
            .find_map(|c| run_case(&engine, &rule, &directory, c))
        {
            failures.push(format!("{}: {why}", rule.id()));
        }
    }
    assert_eq!(ran, 478, "every C# rule has fixtures");
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}

/// The folders of each corpus whose project files write `<Nullable>enable</Nullable>` themselves or through a
/// `Directory.Build.props`; every other file builds with the nullable context off.
fn nullable_folders(corpus: &str) -> Vec<&'static str> {
    match corpus {
        "newtonsoft-json" => vec!["Src/Newtonsoft.Json", "Src/Newtonsoft.Json.FuzzTests"],
        "eshop" => ["tests/Application.UnitTests", "tests/Webhooks.FunctionalTests", "tests/eShop.AppHost.UnitTests", "tests/Basket.FunctionalTests", "tests/ClientApp.UnitTests", "src/HybridApp", "src/WebAppComponents", "src/eShop.AppHost", "src/WebApp", "src/WebhookClient", "src/eShop.ServiceDefaults", "src/Catalog.API"].to_vec(),
        "clean-architecture" => vec![""],
        _ => Vec::new(),
    }
}

/// The projects of a corpus: one that targets .NET 8 for every file, and one for each folder that enables the nullable context.
fn corpus_settings(corpus: &str) -> Vec<ProjectSettings> {
    let base = ProjectSettings { target_frameworks: vec!["net8.0".to_owned()], sdk: Some("Microsoft.NET.Sdk".to_owned()), flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, true), ..ProjectSettings::default() };
    let nullable = nullable_folders(corpus).into_iter().map(|folder| ProjectSettings { directory: [corpus, folder].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("/"), nullable: Some("enable".to_owned()), ..base.clone() });
    std::iter::once(base.clone()).chain(nullable).collect()
}

/// The `.cs` files below `root`, as units named `<corpus>/<path from root>`.
fn corpus_units(corpus: &str, root: &Path) -> Vec<SourceUnit> {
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
fn the_corpora_give_the_committed_counts() {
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
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    let mut findings = Vec::new();
    for (name, folder) in projects {
        let units = corpus_units(name, &repository().join("target/corpus/out/csharp").join(folder));
        let supports = with_project_types(&engine.1, &units, corpus_settings(name));
        let result = engine.0.run(&units, &supports, &rules);
        // `CorpusRun` calls `run` only, so the clone detector of `duplicate-code` reports nothing.
        assert!(result.execution_errors().is_empty(), "{name}: {:?}", result.execution_errors());
        assert!(result.not_run().is_empty(), "{name}: {:?}", result.not_run());
        let syntax = result.findings().iter().filter(|f| f.rule_id() == "syntax").count();
        lines.push(format!("{name} | files {} | not analysed {syntax}", units.len()));
        let gated = target_gate::gated(result.findings().to_vec(), &rules, vec![(format!("{name}/"), repository().join("target/corpus/out/csharp").join(folder))]);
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
