//! Every implemented TypeScript and JavaScript rule runs on its `violating` and `passing` fixtures
//! (the files under `testdata/rules/{typescript,javascript}/<rule>/`) and
//! reports exactly the positions of `expected.txt`. A rule whose check no provider registers fails,
//! so a family of checks that goes missing from the registry fails its rules.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

#[path = "../../ward-analysis-engine/tests/support/rule_fixtures.rs"]
mod rule_fixtures;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_case.rs"]
mod rule_fixtures_case;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_name.rs"]
mod rule_fixtures_name;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_sweep.rs"]
mod rule_fixtures_sweep;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_unknown.rs"]
mod rule_fixtures_unknown;

use rule_fixtures::{fixtures_dir, position};
use rule_fixtures_case::CaseRunner;
use rule_fixtures_name::unit_name;
use rule_fixtures_rules::{read_rules, rule_paths};
use rule_fixtures_sweep::{Sweep, assert_no_failures, sweep};
use rule_fixtures_unknown::{UnknownTypes, reported_on, run_unknown_type, types_rules, unknown_type_case};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_api::domain::port::WorkLimit;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, TaintCheckProvider, FixtureTypeFacts, FrontendSupport, ModifierTables,
    RuleEngine, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleDefinition, is_wanted};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_frontend_node::infrastructure::vue::script_view;
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::application::checks::taint::node_spec_source;
use ward_lang_node::infrastructure::fragment::parse_fragment;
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
    rule_paths(
        &repository().join("crates/ward-lang-node/resources"),
        NODE_RULE_FILES.iter().map(|(name, _)| *name),
    )
}

fn rules() -> Vec<RuleDefinition> {
    read_rules(&rule_files())
        .into_iter()
        .filter(|rule| {
            rule.languages().contains(&AnalysisLanguage::TypeScript)
                || rule.languages().contains(&AnalysisLanguage::JavaScript)
        })
        .collect()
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
    let text = fs::read_to_string(path).expect("the modifier table");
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

/// The engine over the TypeScript and JavaScript rules and the checks the registry knows.
struct Node {
    engine: (RuleEngine, Vec<FrontendSupport>),
    known: Vec<String>,
}

impl Node {
    /// The `line:column` and the message of each finding of the rule on `file`.
    fn reports(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<(String, String)>, String> {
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
        let supports = supports_for(&self.engine, file);
        let others = other_sources(file, language);
        let other_paths: Vec<String> = others.iter().map(|o| o.path().to_owned()).collect();
        let mut units = vec![unit.clone()];
        units.extend(others);
        let scoped = manifest_supports(&supports, &units, &files);
        let rules = std::slice::from_ref(rule);
        let result = self.engine.0.run(std::slice::from_ref(&unit), &scoped, rules);
        if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
            return Err("not run".to_owned());
        }
        let project = self.engine.0.run_project_with_files(&units, &supports, rules, &files);
        let duplicates = self.engine.0.run_duplicates(&units, &supports, rules);
        Ok(result
            .findings()
            .iter()
            .chain(&project)
            .chain(&duplicates)
            .filter(|f| f.rule_id() == rule.id())
            // a `low` finding is checked by the unknown-type contract, not here (#1030)
            .filter(|f| f.certainty() == Certainty::High)
            .filter(|f| !f.file().is_some_and(|path| other_paths.iter().any(|o| o == path)))
            .map(|f| (position(f), f.message().to_owned()))
            .collect())
    }
}

/// The frontends, given the manifests of the project, as the runtime globals a config declares:
/// the gate does so when the folder has any.
fn manifest_supports(supports: &[FrontendSupport], units: &[SourceUnit], files: &ProjectFiles) -> Vec<FrontendSupport> {
    let texts: BTreeMap<String, String> = files
        .paths()
        .filter_map(|path| files.text(path).map(|text| (path.to_owned(), text.to_owned())))
        .collect();
    let limit = Arc::new(WorkLimit::serial());
    supports
        .iter()
        .map(|support| {
            if texts.is_empty() { support.clone() } else { support.for_units(units, &texts, &limit) }
        })
        .collect()
}

impl CaseRunner for Node {
    fn extensions(&self) -> &[&str] {
        &EXTENSIONS
    }

    fn positions(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String> {
        Ok(self.reports(rule, file)?.into_iter().map(|(at, _)| at).collect())
    }

    /// A violating case with an `expected-messages<suffix>.txt` (`line:column message` per finding) must
    /// report those messages too; `None` when it has no such file or the messages match.
    fn further_difference(&self, rule: &RuleDefinition, directory: &Path, suffix: &str, violating: &Path) -> Option<String> {
        let wanted = fs::read_to_string(directory.join(format!("expected-messages{suffix}.txt"))).ok()?;
        let wanted: Vec<&str> = wanted.lines().filter(|line| !line.trim().is_empty()).collect();
        match self.reports(rule, violating) {
            Ok(found) => {
                let found: Vec<String> = found.into_iter().map(|(at, message)| format!("{at} {message}")).collect();
                (found != wanted).then(|| format!("messages of violating{suffix}: {found:?} != {wanted:?}"))
            }
            Err(reason) => Some(reason),
        }
    }
}

impl Sweep for Node {
    fn rules(&self) -> Vec<RuleDefinition> {
        rules()
    }

    fn directory_of(&self, rule: &RuleDefinition) -> PathBuf {
        fixtures_dir(&repository(), rule)
    }

    fn known(&self) -> &[String] {
        &self.known
    }

    fn fails_unregistered_checks(&self) -> bool {
        true
    }
}

impl UnknownTypes for Node {
    fn found(&self, rule: &RuleDefinition, directory: &Path) -> Vec<String> {
        let (file, suffix) = unknown_type_case(directory, self.cases(directory), |stem| self.fixture(directory, stem));
        let text = fs::read_to_string(&file).expect("fixture");
        let language = *rule.languages().iter().next().expect("a language");
        let unit = SourceUnit::new(unit_name(&file), language, text).expect("unit");
        reported_on(&self.engine.0, &self.engine.1, unit, rule, directory, &suffix)
    }
}

/// The engine over the rules, with the checks of the Node providers and the taint checks.
fn node() -> Node {
    let mut providers = node_providers(parse_fragment);
    providers.push(Box::new(TaintCheckProvider::new(node_spec_source())));
    let registry = CheckRegistry::new(providers).expect("registry");
    let known = registry.names().iter().map(|name| (*name).to_owned()).collect();
    Node { engine: engine(registry), known }
}

#[test]
fn every_implemented_node_rule_matches_its_fixtures() {
    assert_no_failures(&sweep(&node()));
}

/// A `TYPES` rule reports no `high` finding and no finding for a type it cannot resolve, when it has no
/// type fact (#1030, owner decision 2026-12-11: partial type facts stay silent): it runs its unknown-type case with no facts and must report exactly the
/// `line:column:low` lines of `expected-unknown-type.txt` (no file: nothing). `WARD_UNKNOWN_TYPE_WRITE=1` writes the
/// files from what the rules report now.
#[test]
fn a_node_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    run_unknown_type(&node(), &types_rules(rules()), &repository());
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
        "ts" | "tsx" | "mts" | "cts" => Some(AnalysisLanguage::TypeScript),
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

/// The other sources of the case's project folder that the rule's language reads (a TypeScript
/// project check reads the JavaScript files too), by their path in the folder: project rules read them for cross-file facts, and their own findings are not compared.
fn other_sources(file: &Path, language: AnalysisLanguage) -> Vec<SourceUnit> {
    let project = project_folder(file);
    let mut files = Vec::new();
    walk(&project, &mut files);
    files.sort();
    files
        .iter()
        .filter_map(|path| language_of(path).filter(|own| reads(language, *own)).map(|own| (path, own)))
        .map(|(path, own)| {
            let relative = path.strip_prefix(&project).expect("inside the project");
            let name = relative.to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(path).expect("project source");
            SourceUnit::new(name, own, text).expect("unit")
        })
        .collect()
}

fn reads(rule: AnalysisLanguage, file: AnalysisLanguage) -> bool {
    rule == file || (rule == AnalysisLanguage::TypeScript && file == AnalysisLanguage::JavaScript)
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
