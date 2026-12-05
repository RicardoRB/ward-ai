//! Every OpenAPI lint rule runs through the real rule engine, from its bundled rule file, on the
//! fixtures under `ward-cli/src/test/resources/rules/openapi/<rule>/`: `violating*.yaml` reports
//! the positions of `expected*.txt` and the messages of `messages*.txt` (`line:column<TAB>message`),
//! `passing*.yaml` reports nothing. The recorded files come from real Spectral runs and are never
//! edited.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, RuleFile,
};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_lang_openapi::application::{OpenApiLanguageFrontend, openapi_providers};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn resources() -> PathBuf {
    Path::new(ROOT).join("resources")
}

/// The rule files, in the order of `OpenApiRuleFiles.java`.
fn rules() -> Vec<RuleDefinition> {
    let list = repository().join(
        "ward-lang-openapi/src/main/java/dev/ward/analysis/application/openapi/OpenApiRuleFiles.java",
    );
    let text = fs::read_to_string(list).expect("the rule file list");
    text.split('"')
        .skip(1)
        .step_by(2)
        .filter(|name| name.ends_with(".toml"))
        .flat_map(|name| {
            let body = fs::read_to_string(resources().join(name)).expect("rule file");
            RuleFile::read(name, &body).expect("valid rule file")
        })
        .collect()
}

fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    let registry = CheckRegistry::new(openapi_providers()).expect("registry");
    let matcher = DeclarativeRuleMatcher::new(registry);
    let frontend = Arc::new(OpenApiLanguageFrontend) as Arc<dyn LanguageFrontend>;
    (
        RuleEngine::new(Arc::new(matcher)),
        vec![FrontendSupport::new(AnalysisLanguage::OpenApi, frontend)],
    )
}

fn findings(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Vec<String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = file.file_name().expect("name").to_string_lossy().into_owned();
    let unit = SourceUnit::new(&name, AnalysisLanguage::OpenApi, &text).expect("unit");
    engine
        .0
        .run_project(&[unit], &engine.1, std::slice::from_ref(rule))
        .iter()
        .map(|f| {
            format!(
                "{}:{}\t{}",
                f.line().unwrap_or(0),
                f.column().unwrap_or(0),
                f.message()
            )
        })
        .collect()
}

fn lines(file: &Path) -> Vec<String> {
    fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| {
            name.strip_prefix("violating")
                .and_then(|rest| rest.strip_suffix(".yaml"))
                .map(str::to_owned)
        })
        .collect();
    found.sort();
    found
}

/// What differed in one case, if anything.
fn run_case(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    directory: &Path,
    case: &str,
) -> Option<String> {
    let found = findings(engine, rule, &directory.join(format!("violating{case}.yaml")));
    let positions: Vec<String> = found
        .iter()
        .map(|f| f.split('\t').next().unwrap_or_default().to_owned())
        .collect();
    let expected = lines(&directory.join(format!("expected{case}.txt")));
    if positions != expected {
        return Some(format!("violating{case}: {positions:?} != {expected:?}"));
    }
    let messages = lines(&directory.join(format!("messages{case}.txt")));
    if !messages.is_empty() && messages != found {
        return Some(format!("violating{case} messages: {found:?} != {messages:?}"));
    }
    let passing = directory.join(format!("passing{case}.yaml"));
    if passing.is_file() {
        let extra = findings(engine, rule, &passing);
        if !extra.is_empty() {
            return Some(format!("passing{case}: {extra:?}"));
        }
    }
    None
}

#[test]
fn every_openapi_rule_matches_its_fixtures() {
    let engine = engine();
    let mut failures = Vec::new();
    let mut checked = 0;
    for rule in rules() {
        let name = rule.id().strip_prefix("ward:openapi/").expect("openapi id");
        let directory = repository().join("ward-cli/src/test/resources/rules/openapi").join(name);
        if !directory.is_dir() {
            continue;
        }
        checked += 1;
        for case in cases(&directory) {
            if let Some(why) = run_case(&engine, &rule, &directory, &case) {
                failures.push(format!("{}: {why}", rule.id()));
            }
        }
    }
    eprintln!("openapi rules with fixtures: {checked}");
    assert!(checked >= 73, "only {checked} rules have fixtures");
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn the_bundled_copies_equal_the_resources_of_the_java_module() {
    let java = repository().join("ward-lang-openapi/src/main/resources");
    for directory in ["openapi/schemas", "rules/openapi"] {
        for entry in fs::read_dir(resources().join(directory)).expect("directory") {
            let name = entry.expect("entry").file_name();
            let relative = Path::new(directory).join(name);
            let ours = fs::read(resources().join(&relative)).expect("crate copy");
            if let Ok(theirs) = fs::read(java.join(&relative)) {
                assert_eq!(ours, theirs, "{}", relative.display());
            }
        }
    }
}
