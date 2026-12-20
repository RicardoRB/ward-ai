//! Every implemented TypeScript and JavaScript rule runs on its `violating` and `passing` fixtures
//! (the files under `testdata/rules/{typescript,javascript}/<rule>/`) and
//! reports exactly the positions of `expected.txt`. A rule whose check is not registered yet is
//! counted as pending, not failed; the summary names the families, so a check that lands moves its
//! rules from pending to passing. `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those
//! checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use toml::Value;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, TaintCheckProvider, FixtureTypeFacts, FrontendSupport, ModifierTables,
    RuleEngine, RuleFile, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{
    OptionValue, ProjectFiles, RuleCapability, RuleDefinition, apply_options, is_wanted,
};
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_frontend::infrastructure::vue::script_view;
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::application::checks::taint::node_spec_source;
use ward_lang_node::infrastructure::matcher::NodeRuleMatcher;
use ward_lang_node::infrastructure::support::{javascript_support, node_manifests, typescript_support};
use ward_lang_node::application::NODE_RULE_FILES;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// The extensions a TypeScript or JavaScript fixture may have; a `vue` fixture is read as the gate reads a component.
const EXTENSIONS: [&str; 7] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "vue"];

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    NODE_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .map(|name| {
            repository()
                .join("crates/ward-lang-node/resources")
                .join(name)
        })
        .collect()
}

fn rules() -> Vec<RuleDefinition> {
    rule_files()
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).expect("rule file");
            RuleFile::read(&file.display().to_string(), &text).expect("valid rule file")
        })
        .filter(|rule| {
            rule.languages().contains(&AnalysisLanguage::TypeScript)
                || rule.languages().contains(&AnalysisLanguage::JavaScript)
        })
        .collect()
}

fn check_of(rule: &RuleDefinition) -> String {
    // A one-line body (`measure=lines; ...`) belongs to the measure matcher, not to a check.
    let Ok(body) = rule.body().parse::<toml::Table>() else {
        return String::new();
    };
    body.get("check")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn fixtures_of(rule: &RuleDefinition) -> PathBuf {
    let name = rule.id().strip_prefix("ward:").expect("ward id");
    repository()
        .join("testdata/rules")
        .join(name)
}

struct NodeModifiers {
    typescript: ModifierTable,
    javascript: ModifierTable,
}

impl ModifierTables for NodeModifiers {
    fn for_language(&self, language: AnalysisLanguage) -> ModifierTable {
        if language == AnalysisLanguage::TypeScript {
            self.typescript.clone()
        } else {
            self.javascript.clone()
        }
    }
}

fn modifier_table(name: &str) -> ModifierTable {
    let path = repository()
        .join("crates/ward-lang-node/resources/rules/modifiers")
        .join(name);
    let text = fs::read_to_string(&path).expect("the modifier table");
    parse_modifier_table(name, &text).expect("modifier table")
}

fn engine(registry: CheckRegistry) -> (RuleEngine, Vec<FrontendSupport>) {
    let modifiers = NodeModifiers {
        typescript: modifier_table("typescript.toml"),
        javascript: modifier_table("javascript.toml"),
    };
    let matcher = DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(modifiers));
    let engine = RuleEngine::new(Arc::new(NodeRuleMatcher::new(Arc::new(matcher))));
    (
        engine,
        vec![
            typescript_support(Arc::new(TypeScriptFrontend)),
            javascript_support(Arc::new(JavaScriptFrontend)),
        ],
    )
}

fn option_value(value: &Value) -> OptionValue {
    match value {
        Value::Integer(n) => OptionValue::Integer(*n),
        Value::Float(f) => OptionValue::Float(*f),
        Value::Boolean(b) => OptionValue::Boolean(*b),
        Value::Array(items) => OptionValue::List(items.iter().map(option_value).collect()),
        Value::Table(table) => OptionValue::Table(table.iter().map(|(k, v)| (k.clone(), option_value(v))).collect()),
        other => OptionValue::Text(other.as_str().unwrap_or_default().to_owned()),
    }
}

fn options_of(directory: &Path, suffix: &str) -> Vec<(String, OptionValue)> {
    let Ok(text) = fs::read_to_string(directory.join(format!("options{suffix}.toml"))) else {
        return Vec::new();
    };
    let table: toml::Table = text.parse().expect("options");
    table
        .iter()
        .map(|(k, v)| (k.clone(), option_value(v)))
        .collect()
}

/// The path the rule sees: the first line of `filename-<fixture>.txt` or else of `filename.txt`
/// beside the fixture, if any.
fn unit_name(file: &Path) -> String {
    let fixture = file
        .file_name()
        .expect("name")
        .to_string_lossy()
        .into_owned();
    let stem = fixture
        .rsplit_once('.')
        .map_or(fixture.as_str(), |(stem, _)| stem);
    let own = file.with_file_name(format!("filename-{stem}.txt"));
    let named = if own.is_file() {
        own
    } else {
        file.with_file_name("filename.txt")
    };
    fs::read_to_string(named).map_or(fixture, |text| text.trim().to_owned())
}

/// The frontends, with the facts of the `types.json` beside the fixture when there is one.
fn supports_for(engine: &(RuleEngine, Vec<FrontendSupport>), file: &Path) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    if !types.is_file() {
        return engine.1.clone();
    }
    let json = fs::read_to_string(&types).expect("types.json");
    let facts =
        FixtureTypeFacts::parse(&json).unwrap_or_else(|e| panic!("{}: {e}", types.display()));
    engine
        .1
        .iter()
        .map(|support| support.clone().with_type_facts(Arc::new(facts.clone())))
        .collect()
}

fn positions(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
) -> Result<Vec<String>, String> {
    reports(engine, rule, file, false)
}

/// The `line:column` of each finding, followed by its message when `with_message`.
fn reports(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    file: &Path,
    with_message: bool,
) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = unit_name(file);
    let text = if name.ends_with(".vue") {
        script_view(&text).expect("a component fixture has a script").text
    } else {
        text
    };
    let language = *rule.languages().iter().next().expect("a language");
    let unit = SourceUnit::new(&name, language, &text).expect("unit");
    let files = manifests(file);
    let texts: BTreeMap<String, String> = files
        .paths()
        .filter_map(|path| files.text(path).map(|text| (path.to_owned(), text.to_owned())))
        .collect();
    let supports = supports_for(engine, file);
    let others = other_sources(file, language);
    let other_paths: Vec<String> = others.iter().map(|o| o.path().to_owned()).collect();
    let mut units = vec![unit.clone()];
    units.extend(others);
    // The gate gives each frontend the manifests of the project, as the runtime globals a config declares.
    let scoped: Vec<FrontendSupport> = supports
        .iter()
        .map(|support| {
            if texts.is_empty() {
                support.clone()
            } else {
                support.for_units(&units, &texts, &std::sync::Arc::new(ward_analysis_api::domain::port::WorkLimit::serial()))
            }
        })
        .collect();
    let result = engine.0.run(
        std::slice::from_ref(&unit),
        &scoped,
        std::slice::from_ref(rule),
    );
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    let project = engine.0.run_project_with_files(
        &units,
        &supports,
        std::slice::from_ref(rule),
        &files,
    );
    let duplicates = engine
        .0
        .run_duplicates(&units, &supports, std::slice::from_ref(rule));
    Ok(result
        .findings()
        .iter()
        .chain(&project)
        .chain(&duplicates)
        .filter(|f| f.rule_id() == rule.id())
        // a `low` finding is checked by the unknown-type contract, not here (#1030)
        .filter(|f| f.certainty() == ward_analysis_api::domain::ir::Certainty::High)
        .filter(|f| {
            !f.file()
                .is_some_and(|path| other_paths.iter().any(|o| o == path))
        })
        .map(|f| {
            let at = format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0));
            if with_message { format!("{at} {}", f.message()) } else { at }
        })
        .collect())
}

/// The project folder of a case, as the Java fixture runner picks it: `passing-project` for a
/// passing case that has one, else `project`.
fn project_folder(file: &Path) -> PathBuf {
    let own = file.with_file_name("passing-project");
    let passing = file
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("passing"));
    if passing && own.is_dir() {
        own
    } else {
        file.with_file_name("project")
    }
}

/// The language of a project file by its extension, as the Java source walk maps it.
fn language_of(path: &Path) -> Option<AnalysisLanguage> {
    match path.extension()?.to_str()? {
        "ts" | "tsx" => Some(AnalysisLanguage::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(AnalysisLanguage::JavaScript),
        _ => None,
    }
}

fn walk(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, found);
        } else if path.is_file() {
            found.push(path);
        }
    }
}

/// The other sources of the case's project folder in the rule's language, by their path in the
/// folder: project rules read them for cross-file facts, and their own findings are not compared.
fn other_sources(file: &Path, language: AnalysisLanguage) -> Vec<SourceUnit> {
    let project = project_folder(file);
    let mut files = Vec::new();
    walk(&project, &mut files);
    files.sort();
    files
        .iter()
        .filter(|path| language_of(path) == Some(language))
        .map(|path| {
            let relative = path.strip_prefix(&project).expect("inside the project");
            let name = relative.to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(path).expect("project source");
            SourceUnit::new(&name, language, &text).expect("unit")
        })
        .collect()
}

/// The manifests of the case's project folder, as the Java fixture runner reads them: every
/// `package.json`, `pnpm-workspace.yaml` and config file the Node checks read, by its path in the
/// folder, installed packages included. A case without the folder has none.
fn manifests(file: &Path) -> ProjectFiles {
    let project = project_folder(file);
    let names = node_manifests();
    let mut files = Vec::new();
    walk(&project, &mut files);
    let relatives: Vec<(&PathBuf, String)> = files
        .iter()
        .map(|path| {
            let relative = path.strip_prefix(&project).expect("inside the project");
            (path, relative.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    let texts = relatives
        .iter()
        .filter(|(_, relative)| is_wanted(&names, relative))
        .map(|(path, relative)| (relative.clone(), fs::read_to_string(path).expect("project manifest")))
        .collect();
    // as the gate does, every file of the folder exists, whether or not its text is read
    let existing = relatives.into_iter().map(|(_, relative)| relative).collect();
    ProjectFiles::with_existing(texts, existing)
}

/// The fixture `<stem>.<ext>` of a folder, whatever its extension.
fn fixture(directory: &Path, stem: &str) -> Option<PathBuf> {
    EXTENSIONS
        .iter()
        .map(|ext| directory.join(format!("{stem}.{ext}")))
        .find(|path| path.is_file())
}

fn cases(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(directory)
        .expect("fixture folder")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| {
            let (stem, ext) = name.rsplit_once('.')?;
            let case = stem.strip_prefix("violating-")?;
            EXTENSIONS.contains(&ext).then(|| case.to_owned())
        })
        .collect();
    found.sort();
    if fixture(directory, "violating").is_some() {
        found.insert(0, String::new());
    }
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

/// A violating case with an `expected-messages<suffix>.txt` (`line:column message` per finding) must
/// report those messages too; `None` when it has no such file or the messages match.
fn message_difference(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    directory: &Path,
    suffix: &str,
    violating: &Path,
) -> Option<String> {
    let wanted = fs::read_to_string(directory.join(format!("expected-messages{suffix}.txt"))).ok()?;
    let wanted: Vec<&str> = wanted.lines().filter(|line| !line.trim().is_empty()).collect();
    match reports(engine, rule, violating, true) {
        Ok(found) if found == wanted => None,
        Ok(found) => Some(format!("messages of violating{suffix}: {found:?} != {wanted:?}")),
        Err(reason) => Some(reason),
    }
}

/// `None` when the case passes, else what differed.
fn run_case(
    engine: &(RuleEngine, Vec<FrontendSupport>),
    rule: &RuleDefinition,
    directory: &Path,
    case: &str,
) -> Option<String> {
    let suffix = if case.is_empty() {
        String::new()
    } else {
        format!("-{case}")
    };
    let configured = apply_options(rule, &options_of(directory, &suffix)).expect("options");
    let Some(violating) = fixture(directory, &format!("violating{suffix}")) else {
        return Some(format!("no violating{suffix} fixture"));
    };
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
    if let Some(difference) = message_difference(engine, &configured, directory, &suffix, &violating) {
        return Some(difference);
    }
    if let Some(passing) = fixture(directory, &format!("passing{suffix}")) {
        return match positions(engine, &configured, &passing) {
            Ok(found) if found.is_empty() => None,
            Ok(found) => Some(format!("passing{suffix}: {found:?}")),
            Err(reason) => Some(reason),
        };
    }
    None
}

#[test]
fn every_implemented_node_rule_matches_its_fixtures() {
    let mut providers = node_providers();
    providers.push(Box::new(TaintCheckProvider::new(node_spec_source())));
    let registry = CheckRegistry::new(providers).expect("registry");
    let known: Vec<String> = registry.names().iter().map(|n| (*n).to_owned()).collect();
    let only: Vec<String> = std::env::var("WARD_FIXTURES_CHECK")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let engine = engine(registry);
    let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut failures = Vec::new();
    let mut pending = 0;
    let mut pending_by: BTreeMap<String, usize> = BTreeMap::new();
    let mut other = 0;
    let mut awaiting = 0;
    for rule in rules() {
        let check = check_of(&rule);
        let directory = fixtures_of(&rule);
        if !directory.is_dir() || (!only.is_empty() && !only.contains(&check)) {
            continue;
        }
        let check = if check.is_empty() {
            other += 1;
            "structural".to_owned()
        } else {
            check
        };
        if check != "forbidden-node" && check != "structural" && !known.contains(&check) {
            pending += 1;
            *pending_by.entry(check).or_default() += 1;
            continue;
        }
        let entry = tally.entry(check).or_default();
        entry.1 += 1;
        let result = cases(&directory).iter().find_map(|c| run_case(&engine, &rule, &directory, c));
        match result {
            None => entry.0 += 1,
            Some(why) if why == "not run" && rule.capability() != RuleCapability::Syntax => {
                entry.1 -= 1;
                awaiting += 1;
            }
            Some(why) => failures.push(format!("{}: {why}", rule.id())),
        }
    }
    for (check, (passed, total)) in &tally {
        eprintln!("fixtures {check}: {passed}/{total}");
    }
    for (check, count) in &pending_by {
        eprintln!("pending {check}: {count}");
    }
    eprintln!(
        "fixtures pending (check not ported): {pending}; awaiting a view: {awaiting}; structural: {other}"
    );
    assert!(
        failures.is_empty(),
        "{} failing:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The fixture of the unknown-type case of a rule: `unknown-type.<ext>` when the folder has one, else
/// the first violating file that reports. Returns the file and the suffix of its options.
fn unknown_type_case(directory: &Path) -> (PathBuf, String) {
    if let Some(own) = fixture(directory, "unknown-type") {
        return (own, String::new());
    }
    let suffix = cases(directory)
        .into_iter()
        .map(|case| if case.is_empty() { case } else { format!("-{case}") })
        .find(|suffix| !expected(directory, suffix).is_empty())
        .expect("a violating fixture that reports");
    let file = fixture(directory, &format!("violating{suffix}")).expect("the violating fixture");
    (file, suffix)
}

/// A `TYPES` rule reports no `high` finding and no finding for a type it cannot resolve, when it has no
/// type fact (#1030, owner decision 2026-12-11: partial type facts stay silent): it runs its unknown-type case with no facts and must report exactly the
/// `line:column:low` lines of `expected-unknown-type.txt` (no file: nothing). `WARD_UNKNOWN_TYPE_WRITE=1` writes the
/// files from what the rules report now.
#[test]
fn a_node_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    let mut providers = node_providers();
    providers.push(Box::new(TaintCheckProvider::new(node_spec_source())));
    let engine = engine(CheckRegistry::new(providers).expect("registry"));
    let write = std::env::var("WARD_UNKNOWN_TYPE_WRITE").is_ok_and(|value| value == "1");
    let mut failures = Vec::new();
    let mut checked = 0;
    for rule in rules().into_iter().filter(|rule| rule.capability() == RuleCapability::Types) {
        checked += 1;
        let directory = fixtures_of(&rule);
        let (file, suffix) = unknown_type_case(&directory);
        let text = fs::read_to_string(&file).expect("fixture");
        let language = *rule.languages().iter().next().expect("a language");
        let unit = SourceUnit::new(unit_name(&file), language, &text).expect("unit");
        let configured = apply_options(&rule, &options_of(&directory, &suffix)).expect("options");
        let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, std::slice::from_ref(&configured));
        assert!(result.execution_errors().is_empty() && result.not_run().is_empty(), "{} did not run", rule.id());
        let mut found: Vec<String> = result
            .findings()
            .iter()
            .filter(|finding| finding.rule_id() == rule.id())
            .map(|finding| format!("{}:{}:{}", finding.line().unwrap_or(0), finding.column().unwrap_or(0), finding.certainty().key()))
            .collect();
        found.sort();
        found.dedup();
        let expectation = directory.join("expected-unknown-type.txt");
        if write && found.is_empty() {
            let _ = fs::remove_file(&expectation);
        } else if write && found.iter().all(|line| line.ends_with(":low")) {
            fs::write(&expectation, found.join("\n") + "\n").expect("write the expectation");
        }
        match fs::read_to_string(&expectation) {
            Err(_) if found.is_empty() => {}
            Err(_) => failures.push(format!("{}: reports {found:?} with no input type and no expected-unknown-type.txt", rule.id())),
            Ok(text) => {
                let wanted: Vec<String> = text.lines().filter(|line| !line.trim().is_empty()).map(str::to_owned).collect();
                if wanted.is_empty() || wanted.iter().any(|line| !line.ends_with(":low")) {
                    failures.push(format!("{}: expected-unknown-type.txt holds a line that is not line:column:low", rule.id()));
                } else if wanted != found {
                    failures.push(format!("{}: {found:?} != {wanted:?}", rule.id()));
                }
            }
        }
    }
    assert!(checked > 0);
    assert!(failures.is_empty(), "{} of {checked}:\n{}", failures.len(), failures.join("\n"));
}
