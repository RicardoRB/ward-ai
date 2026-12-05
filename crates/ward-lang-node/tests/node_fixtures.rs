//! Every implemented TypeScript and JavaScript rule runs on its `violating` and `passing` fixtures
//! (the files under `ward-cli/src/test/resources/rules/{typescript,javascript}/<rule>/`) and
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
    OptionValue, ProjectFiles, RuleCapability, RuleDefinition, apply_options,
};
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::application::checks::taint::node_spec_source;
use ward_lang_node::domain::project::implicit::config_file_names;
use ward_lang_node::infrastructure::matcher::NodeRuleMatcher;
use ward_lang_node::infrastructure::support::{javascript_support, typescript_support};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// The extensions a TypeScript or JavaScript fixture may have.
const EXTENSIONS: [&str; 6] = ["ts", "tsx", "js", "jsx", "mjs", "cjs"];

fn repository() -> PathBuf {
    Path::new(ROOT).join("../..")
}

fn rule_files() -> Vec<PathBuf> {
    let list = repository()
        .join("ward-lang-node/src/main/java/dev/ward/analysis/application/node/NodeRuleFiles.java");
    let text = fs::read_to_string(list).expect("the rule file list");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|line| line.split('"').next())
        .filter(|name| name.ends_with(".toml") && !name.contains("modifiers"))
        .map(|name| {
            repository()
                .join("ward-lang-node/src/main/resources")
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
        .join("ward-cli/src/test/resources/rules")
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
        .join("ward-lang-node/src/main/resources/rules/modifiers")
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
    let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let name = unit_name(file);
    let language = *rule.languages().iter().next().expect("a language");
    let unit = SourceUnit::new(&name, language, &text).expect("unit");
    let supports = supports_for(engine, file);
    let result = engine.0.run(
        std::slice::from_ref(&unit),
        &supports,
        std::slice::from_ref(rule),
    );
    if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
        return Err("not run".to_owned());
    }
    let others = other_sources(file, language);
    let other_paths: Vec<String> = others.iter().map(|o| o.path().to_owned()).collect();
    let mut units = vec![unit];
    units.extend(others);
    let project = engine.0.run_project_with_files(
        &units,
        &supports,
        std::slice::from_ref(rule),
        &manifests(file),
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
        .filter(|f| {
            !f.file()
                .is_some_and(|path| other_paths.iter().any(|o| o == path))
        })
        .map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0)))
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
    let mut names = config_file_names();
    names.extend(["package.json", "pnpm-workspace.yaml"].map(str::to_owned));
    let mut files = Vec::new();
    walk(&project, &mut files);
    let texts = files
        .iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| names.contains(name.to_string_lossy().as_ref()))
        })
        .map(|path| {
            let relative = path.strip_prefix(&project).expect("inside the project");
            let text = fs::read_to_string(path).expect("project manifest");
            (relative.to_string_lossy().replace('\\', "/"), text)
        })
        .collect();
    ProjectFiles::new(texts)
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
    if let Some(passing) = fixture(directory, &format!("passing{suffix}")) {
        return match positions(engine, &configured, &passing) {
            Ok(found) if found.is_empty() => None,
            Ok(found) => Some(format!("passing{suffix}: {found:?}")),
            Err(reason) => Some(reason),
        };
    }
    None
}

/// Fixture results that wait on a piece of 0.12.x that Rust has not ported yet (the engine's taint
/// analysis, or `NodeProgramData`), each with the result it gives now. A result that changes fails
/// the run, so the list says exactly what is open.
const KNOWN_GAPS: [(&str, &str, &str); 6] = [
    ("ward:typescript/path-traversal", "passing: [\"159:10\", \"168:10\", \"198:10\", \"207:12\"]", "MemberLookups, ListingMarks"),
    ("ward:javascript/path-traversal", "passing: [\"73:10\", \"82:10\", \"112:10\", \"121:12\"]", "MemberLookups, ListingMarks"),
    ("ward:typescript/xss", "passing: [\"44:3\"]", "TypedCalls: a helper that sets plain-text headers on the response"),
    ("ward:javascript/xss", "passing: [\"14:3\"]", "TypedCalls: a helper that sets plain-text headers on the response"),
    ("ward:typescript/dom-xss", "passing: [\"46:3\"]", "NodeProgramData: a parameter every caller feeds from a constant array"),
    ("ward:typescript/unsafe-framework-trust", "passing: [\"22:14\"]", "NodeProgramData: a loop over a constant array"),
];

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
        let gap = KNOWN_GAPS.iter().find(|(id, _, _)| *id == rule.id());
        match (result, gap) {
            (None, Some(_)) => failures.push(format!("{}: the gap closed; remove it from KNOWN_GAPS", rule.id())),
            (None, None) => entry.0 += 1,
            (Some(why), Some((_, now, reason))) if why == *now => {
                entry.1 -= 1;
                eprintln!("known gap ({reason}): {}", rule.id());
            }
            (Some(why), _) if why == "not run" && rule.capability() != RuleCapability::Syntax => {
                entry.1 -= 1;
                awaiting += 1;
            }
            (Some(why), _) => failures.push(format!("{}: {why}", rule.id())),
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

/// The TypeScript and JavaScript files of an extracted corpus, as 0.12.x's `NodeCorpus` lists
/// them: outside `node_modules` and build folders, without declaration and minified files.
fn corpus_units(root: &Path) -> Vec<SourceUnit> {
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    files
        .iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            let name = path.file_name()?.to_string_lossy().into_owned();
            let folders: Vec<&str> = relative.split('/').collect();
            let skipped = relative.contains("node_modules")
                || name.ends_with(".d.ts")
                || [".min.js", ".min.mjs", ".min.cjs"].iter().any(|end| name.ends_with(end))
                || folders[..folders.len() - 1].iter().any(|part| ["target", "build", "dist", "mutants"].contains(part));
            let language = match path.extension()?.to_str()? {
                "ts" | "tsx" | "mts" | "cts" => AnalysisLanguage::TypeScript,
                "js" | "jsx" | "mjs" | "cjs" => AnalysisLanguage::JavaScript,
                _ => return None,
            };
            let text = fs::read_to_string(path).ok()?;
            (!skipped).then(|| SourceUnit::new(&relative, language, &text).expect("unit"))
        })
        .collect()
}

/// The findings of every pass of `rules` over `units`, counted by rule id.
fn corpus_counts(units: &[SourceUnit], rules: &[RuleDefinition]) -> BTreeMap<String, usize> {
    let mut providers = node_providers();
    providers.push(Box::new(TaintCheckProvider::new(node_spec_source())));
    let engine = engine(CheckRegistry::new(providers).expect("registry"));
    // Like GotBenchmarkSmokeTest: the per-unit pass only, without project or duplicate rules.
    let result = engine.0.run(units, &engine.1, rules);
    let mut counts = BTreeMap::new();
    let dump = std::env::var("WARD_CORPUS_DUMP").is_ok();
    for finding in result.findings() {
        if dump {
            eprintln!("{} {}:{} {}", finding.rule_id(), finding.file().unwrap_or_default(), finding.line().unwrap_or(0), finding.message());
        }
        *counts.entry(finding.rule_id().to_owned()).or_insert(0) += 1;
    }
    counts
}

/// The `rule | findings N` lines of a committed corpus report, rules without findings left out.
fn reported(name: &str) -> BTreeMap<String, usize> {
    let text = fs::read_to_string(repository().join("ward-cli/src/test/resources/benchmark").join(name)).expect("report");
    text.lines()
        .filter(|line| line.starts_with("ward:"))
        .filter_map(|line| {
            let mut parts = line.split(" | ");
            let id = parts.next()?.trim().to_owned();
            let count = parts.next()?.trim().strip_prefix("findings ")?.parse().ok()?;
            (count > 0).then_some((id, count))
        })
        .collect()
}

fn differences(found: &BTreeMap<String, usize>, expected: &BTreeMap<String, usize>) -> Vec<String> {
    let ids: std::collections::BTreeSet<&String> = found.keys().chain(expected.keys()).collect();
    ids.into_iter()
        .filter_map(|id| {
            let (now, then) = (found.get(id).copied().unwrap_or(0), expected.get(id).copied().unwrap_or(0));
            (now != then).then(|| format!("{id}: {now} (0.12.x {then})"))
        })
        .collect()
}

/// Every TypeScript and JavaScript rule, with its default options, over got v16.2.0 gives the
/// per-rule counts of `got-report.txt`. `WARD_CORPUS_GOT` names the extracted archive.
#[test]
fn got_counts_match_the_committed_report() {
    let Ok(directory) = std::env::var("WARD_CORPUS_GOT") else {
        return;
    };
    let units = corpus_units(Path::new(&directory));
    // `WARD_CORPUS_RULES=a,b` limits the run to those rule ids, to look at one difference.
    let only: Vec<String> = std::env::var("WARD_CORPUS_RULES").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default();
    let rules: Vec<RuleDefinition> = rules().into_iter().filter(|rule| only.is_empty() || only.iter().any(|id| id == rule.id())).collect();
    let counts = corpus_counts(&units, &rules);
    let mut expected = reported("got-report.txt");
    if !only.is_empty() {
        expected.retain(|id, _| only.contains(id));
    }
    let differ = differences(&counts, &expected);
    eprintln!("got: {} files, {} rules with findings", units.len(), counts.len());
    assert!(differ.is_empty(), "{} rules differ:\n{}", differ.len(), differ.join("\n"));
}
