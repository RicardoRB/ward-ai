//! The project a C# fixture or corpus file is built in: its settings and the type facts of its units.
use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_engine::application::rule::{FixtureTypeFacts, FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_lang_csharp::domain::types::{CSharpTypeFacts, ProjectFlag, ProjectFlags, ProjectSettings};

/// The project a fixture is built in: `project-<case>.txt` or `project.txt` beside it, with the
/// lines `generate=false|unknown` (the build does not write the assembly attributes, or it is not known), `neutral=1`,
/// `resx=1`, `attributes=System.CLSCompliant,...` (items of the project), `target=net9.0,net8.0`, `lang=13`, `nullable=enable`, `root=Acme` and `folder=Models/Sub` (the
/// folder of the file below the project, which is the folder of the fixtures); else, for a case file
/// named `<case>-net6.cs` or `<case>-net48.cs`, a project that targets that framework; else a project
/// that targets the framework a `net10.txt` or `net8.txt` beside it names; else no project. An `exe.txt` beside it makes the
/// project build an executable.
pub fn fixture_project(file: &Path) -> Vec<ProjectSettings> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let case = stem.split_once('-').map_or(String::new(), |(_, case)| format!("-{case}"));
    let written = [format!("project{case}.txt"), "project.txt".to_owned()].iter().find_map(|name| fs::read_to_string(file.with_file_name(name)).ok());
    let exe = file.with_file_name("exe.txt").is_file();
    let mut settings = ProjectSettings { sdk: Some("Microsoft.NET.Sdk".to_owned()), flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, true), generate_assembly_info: Some(true), output_type: exe.then(|| "Exe".to_owned()), ..ProjectSettings::default() };
    let Some(written) = written else {
        let Some(moniker) = framework_of(file).or_else(|| marked_framework(file)) else { return Vec::new() };
        settings.target_frameworks = vec![moniker.to_owned()];
        return vec![settings];
    };
    for (key, value) in written.lines().filter_map(|line| line.split_once('=')) {
        apply_key(&mut settings, key.trim(), value);
    }
    vec![settings]
}

/// One `key=value` line of a project file of a fixture.
fn apply_key(settings: &mut ProjectSettings, key: &str, value: &str) {
    match key {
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

/// The folder below the project that the project file of a fixture gives its file.
pub fn fixture_folder(file: &Path) -> Option<String> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let case = stem.split_once('-').map_or(String::new(), |(_, case)| format!("-{case}"));
    let written = [format!("project{case}.txt"), "project.txt".to_owned()].iter().find_map(|name| fs::read_to_string(file.with_file_name(name)).ok())?;
    written.lines().filter_map(|line| line.split_once('=')).find(|(key, _)| key.trim() == "folder").map(|(_, value)| value.trim().to_owned())
}

/// The supports with the type facts of the project the units of a run make up.
pub fn with_project_types(supports: &[FrontendSupport], units: &[SourceUnit], settings: Vec<ProjectSettings>) -> Vec<FrontendSupport> {
    let facts: Arc<dyn TypeFacts> = Arc::new(CSharpTypeFacts::with_settings(settings));
    supports.iter().map(|support| support.clone().with_type_facts(Arc::clone(&facts)).for_units(units, &std::collections::BTreeMap::new(), &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))).collect()
}

/// The target framework a case file names with a suffix such as `-net6` or `-net48`.
pub fn framework_of(file: &Path) -> Option<&'static str> {
    let stem = file.file_stem()?.to_string_lossy().into_owned();
    ["net6.0", "net7.0", "net8.0", "net10.0", "net48"].into_iter().find(|moniker| stem.ends_with(&format!("-{}", moniker.trim_end_matches(".0"))))
}

/// The framework a marker file beside the fixture names: `net10.txt` for .NET 10, `net8.txt` for .NET 8.
pub fn marked_framework(file: &Path) -> Option<&'static str> {
    [("net10.txt", "net10.0"), ("net8.txt", "net8.0")].into_iter().find(|(marker, _)| file.with_file_name(marker).is_file()).map(|(_, moniker)| moniker)
}

/// The frontend with the facts of the `types.json` beside the fixture, when it has one.
pub fn supports_for(engine: &(RuleEngine, Vec<FrontendSupport>), file: &Path, rule: &RuleDefinition, units: &[SourceUnit]) -> Vec<FrontendSupport> {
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
