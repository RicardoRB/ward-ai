//! Check 1: every rule and build-policy fixture, analysed through the program's own CLI.
//!
//! The entry point is a throwaway project: the fixture file is copied in under the name the rule
//! sees, `ward.toml` enables one gate, `ward-rules.toml` selects the one rule (with the options of
//! the fixture case), and `ward check --format json --max-findings 0 --gate <gate>` reports.
//! Only the findings of that rule are compared with `expected.txt`.
//!
//! The project a fixture stands in and the certainty of the findings are read as the fixture tests
//! of the language crates read them; `Reading` names the three ways.

use crate::fixture_project::{self, Layout};
use crate::json::Intended;
use crate::run::{Scratch, Ward, parallel, say, ward_toml};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gate {
    /// The `ward` gate: `ward:<language>/<rule>`, `line:column`.
    Rules,
    /// The `secrets` gate: all secret rules run, one rule is compared.
    Secrets,
    /// The `build-policy` gate: `ward:build/<rule>`, `path:line`.
    BuildPolicy,
    /// The `openapi-lint` gate over the one spec of the project.
    OpenApi,
}

impl Gate {
    /// The gate's name in `ward.toml` and for `--gate`, and its `uses` type.
    fn name(self) -> &'static str {
        match self {
            Gate::Rules => "ward",
            Gate::Secrets => "secrets",
            Gate::BuildPolicy => "build-policy",
            Gate::OpenApi => "openapi-lint",
        }
    }
}

/// How the certainty of a finding counts. A line `12:5:low` always wants a finding of low
/// certainty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// A plain `12:5` wants high certainty (C#, and every other case not named below).
    Exact,
    /// A finding of low certainty is not compared: the fixture tests leave it out (Kotlin, the
    /// Java rules that read types, and Swift, TypeScript and JavaScript without an
    /// `expected-low` file for the case).
    HighOnly,
    /// The fixture tests compare places only, so a plain `12:5` is met by either certainty
    /// (Python, Rust, Android, and the Java rules that do not read types).
    AnyOnPlain,
}

/// One fixture file to analyse, with what it must report.
#[derive(Debug, Clone)]
pub struct Case {
    gate: Gate,
    /// `java/aa-assertion-of-arguments` or `build-policy/maven/no-dynamic-version`.
    pub rule: String,
    /// `violating`, `passing-small`, ...
    pub label: String,
    /// `ward-rules.toml` group and name, e.g. `java` and `aa-assertion-of-arguments`.
    group: String,
    name: String,
    /// Files to copy into the project: (relative path, source file).
    files: Vec<(String, PathBuf)>,
    /// Files the harness writes: the manifest that makes the CLI detect the language.
    generated: Vec<(String, String)>,
    /// The other files of the project whose findings do not count, as the fixture tests count
    /// those of the fixture file.
    other_files: BTreeSet<String>,
    options: String,
    /// The lines of `ward-rules.toml` under `[target-version]`, if the rule has a language.
    target: Option<String>,
    reading: Reading,
    expected: Vec<String>,
}

/// A fixture the harness cannot ask the CLI to run; listed, not failed.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub rule: String,
    pub reason: &'static str,
}

const NO_TYPE_FACTS: &str =
    "types.json: the CLI has no way to receive type facts (proposal: check --type-facts <file>)";
const TEST_ONLY: &str = "test-only example rule (rules-examples/): no rule set contains it";
const NEEDS_MAVEN: &str = "needs a real Maven run (EnforcerParitySmokeTest covers it)";

fn read_lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The fixture file `<kind><suffix>.<ext>` of a rule folder, if any.
fn source(dir: &Path, base: &str, text: bool) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            let name = file_name(p);
            name.starts_with(&format!("{base}."))
                && !name.ends_with(".toml")
                && (text || !name.ends_with(".txt"))
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The path the rule sees: the one of `path-<base>.txt` (Python and Android), else of
/// `filename-<base>.txt`, else of `filename.txt`, else the file's name.
fn unit_name(dir: &Path, base: &str, file: &Path, language: &str) -> String {
    let path = match language {
        "python" => Some(format!("path-{base}.txt")),
        "android" => Some(format!(
            "path{}.txt",
            base.trim_start_matches("violating").trim_start_matches("passing")
        )),
        _ => None,
    };
    let names = [format!("filename-{base}.txt"), "filename.txt".to_owned()];
    for name in path.into_iter().chain(names) {
        if let Ok(text) = fs::read_to_string(dir.join(name)) {
            return text.lines().next().unwrap_or("").trim().to_owned();
        }
    }
    match language {
        // The CLI finds these by name, as it does in a real project.
        "android" => "AndroidManifest.xml".to_owned(),
        "openapi" => "openapi.yaml".to_owned(),
        _ => file_name(file),
    }
}

/// The files `<base>_<name>` beside a fixture, each under the path the rule sees for it: the rest
/// of the project of a case, such as `violating_peer.py`.
fn companions(dir: &Path, base: &str, language: &str) -> Vec<(String, PathBuf)> {
    let prefix = format!("{base}_");
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| file_name(path).starts_with(&prefix))
        .map(|path| {
            let name = file_name(&path);
            let stem = name.split('.').next().unwrap_or(&name);
            (unit_name(dir, stem, &path, language), path)
        })
        .collect()
}

fn tree_files(root: &Path, prefix: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let relative = prefix.join(entry.file_name());
        if path.is_dir() {
            tree_files(&path, &relative, out);
        } else {
            out.push((relative.to_string_lossy().replace('\\', "/"), path));
        }
    }
}

/// The suffixes of the fixture variants of a rule: none, then one for each `violating-<case>` or
/// `passing-<case>` file. A case may have only its `passing` file.
fn variant_suffixes(dir: &Path) -> Vec<String> {
    let mut extra: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.path().is_file())
                .filter_map(|e| {
                    let name = file_name(&e.path());
                    let stem = name.split('.').next()?;
                    let case = stem
                        .strip_prefix("violating-")
                        .or_else(|| stem.strip_prefix("passing-"))?;
                    // `passing-<case>_peer` is a companion of a case, not a case.
                    (!case.contains('_')).then(|| format!("-{case}"))
                })
                .collect()
        })
        .unwrap_or_default();
    extra.sort();
    extra.dedup();
    let mut suffixes = vec![String::new()];
    suffixes.extend(extra);
    suffixes
}

/// The project tree that goes with a fixture.
fn project_tree(dir: &Path, kind: &str) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    let project = if kind == "passing" && dir.join("passing-project").is_dir() {
        "passing-project"
    } else {
        "project"
    };
    tree_files(&dir.join(project), Path::new(""), &mut files);
    files
}

/// What a case must report, and how certainty counts.
struct Wanted {
    lines: Vec<String>,
    reading: Reading,
}

/// `expected<suffix>.txt` of a violating case, and for the languages whose tests keep low findings
/// apart, `expected-low<suffix>.txt`. `typed` says whether the rule reads types.
fn wanted(language: &str, dir: &Path, kind: &str, suffix: &str, typed: bool) -> Wanted {
    let violating = kind == "violating";
    let mut lines = if violating {
        read_lines(&dir.join(format!("expected{suffix}.txt")))
    } else {
        Vec::new()
    };
    let low = dir.join(format!("expected-low{suffix}.txt"));
    let apart = matches!(language, "swift" | "typescript" | "javascript");
    let low_checked = apart
        && low.is_file()
        // The Node tests check the low findings of the case with no name only, and then its
        // passing file must report nothing at all; the Swift tests check violating files.
        && if language == "swift" { violating } else { suffix.is_empty() };
    let reading = match language {
        "kotlin" => Reading::HighOnly,
        "java" if typed => Reading::HighOnly,
        "java" | "python" | "rust" | "android" => Reading::AnyOnPlain,
        _ if apart && !low_checked => Reading::HighOnly,
        _ => Reading::Exact,
    };
    if violating && low_checked {
        lines.extend(read_lines(&low).into_iter().map(|line| format!("{}{LOW}", line.trim())));
    }
    Wanted { lines, reading }
}

/// `language/name` of the Java rules of the repository that read types, from their rule files.
/// `resources` is `<repository>/testdata`.
fn java_typed_rules(resources: &Path) -> BTreeSet<String> {
    let folder = resources.join("../crates/ward-lang-jvm/resources/rules/java");
    let mut typed = BTreeSet::new();
    for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
        // Clean-room rule: the files derived from that tool are never opened.
        if file_name(&path).contains("semgrep") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_default();
        for block in text.split("[[rules]]") {
            let value = |key: &str| {
                block.lines().find_map(|line| {
                    let (name, value) = line.split_once('=')?;
                    (name.trim() == key).then(|| value.trim().trim_matches('"'))
                })
            };
            if value("capability") == Some("TYPES")
                && let Some(id) = value("id").and_then(|id| id.strip_prefix("ward:"))
            {
                typed.insert(id.to_owned());
            }
        }
    }
    typed
}

fn gate_of(language: &str) -> Gate {
    match language {
        "secrets" => Gate::Secrets,
        "openapi" => Gate::OpenApi,
        _ => Gate::Rules,
    }
}

/// The cases of `rules/<language>/<name>`: every `violating[-case]` and its `passing[-case]`.
fn rule_cases(
    language: &str,
    dir: &Path,
    typed: &BTreeSet<String>,
    cases: &mut Vec<Case>,
    skipped: &mut Vec<Skipped>,
) {
    let name = file_name(dir);
    let rule = format!("{language}/{name}");
    if dir.join("types.json").is_file() {
        skipped.push(Skipped {
            rule,
            reason: NO_TYPE_FACTS,
        });
        return;
    }
    let suffixes = variant_suffixes(dir);
    let secrets = language == "secrets";
    for suffix in suffixes {
        let options =
            fs::read_to_string(dir.join(format!("options{suffix}.toml"))).unwrap_or_default();
        for kind in ["violating", "passing"] {
            let base = format!("{kind}{suffix}");
            let Some(file) = source(dir, &base, secrets) else {
                continue;
            };
            let unit = if secrets {
                file_name(&file)
            } else {
                unit_name(dir, &base, &file, language)
            };
            let mut files = project_tree(dir, kind);
            files.extend(companions(dir, &base, language));
            let Layout {
                unit,
                files: project,
                generated,
            } = fixture_project::layout(language, dir, &suffix, unit);
            files.extend(project);
            let other_files = other_files(language, &files);
            files.push((unit, file));
            let wanted = wanted(language, dir, kind, &suffix, typed.contains(&rule));
            cases.push(Case {
                gate: gate_of(language),
                rule: rule.clone(),
                label: base,
                group: language.to_owned(),
                name: name.clone(),
                files,
                other_files,
                generated,
                options: options.clone(),
                target: fixture_project::target_version(language, &name),
                reading: wanted.reading,
                expected: wanted.lines,
            });
        }
    }
}

/// The files of `files` whose findings do not count. The node fixture tests drop only those of
/// the other sources, so a rule that reports on the `package.json` of a project still counts; the
/// other languages count the fixture file alone.
fn other_files(language: &str, files: &[(String, PathBuf)]) -> BTreeSet<String> {
    let node = matches!(language, "typescript" | "javascript");
    let source = |name: &str| {
        Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| NODE_SOURCES.contains(&e))
    };
    files
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !node || source(name))
        .cloned()
        .collect()
}

const NODE_SOURCES: [&str; 9] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "vue"];

/// `key=value` lines of a build-policy `options.txt` as TOML.
fn build_options(text: &str) -> String {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| {
            let value = value.trim();
            let plain = value.parse::<i64>().is_ok() || value == "true" || value == "false";
            if plain {
                format!("{} = {value}\n", key.trim())
            } else {
                format!("{} = \"{value}\"\n", key.trim())
            }
        })
        .collect()
}

fn build_cases(root: &Path, cases: &mut Vec<Case>, skipped: &mut Vec<Skipped>) {
    for tool in subdirs(root) {
        let tool_name = file_name(&tool);
        for rule_dir in subdirs(&tool) {
            let name = file_name(&rule_dir);
            let rule = format!("build-policy/{tool_name}/{name}");
            if tool_name == "maven-inventory" {
                skipped.push(Skipped {
                    rule,
                    reason: NEEDS_MAVEN,
                });
                continue;
            }
            for kind in ["violating", "passing"] {
                let folder = rule_dir.join(kind);
                if !folder.is_dir() {
                    continue;
                }
                let mut files = Vec::new();
                tree_files(&folder, Path::new(""), &mut files);
                files.retain(|(rel, _)| rel != "expected.txt" && rel != "options.txt");
                let options = build_options(
                    &fs::read_to_string(folder.join("options.txt")).unwrap_or_default(),
                );
                cases.push(Case {
                    gate: Gate::BuildPolicy,
                    rule: rule.clone(),
                    label: kind.to_owned(),
                    group: "build".to_owned(),
                    name: name.clone(),
                    files,
                    other_files: BTreeSet::new(),
                    generated: Vec::new(),
                    options,
                    target: None,
                    reading: Reading::Exact,
                    expected: if kind == "violating" {
                        read_lines(&folder.join("expected.txt"))
                    } else {
                        Vec::new()
                    },
                });
            }
        }
    }
}

/// `language/name` of every rule defined in `<resources>/rules-examples/*.toml`.
fn example_rules(resources: &Path) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for entry in fs::read_dir(resources.join("rules-examples"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let text = fs::read_to_string(entry.path()).unwrap_or_default();
        for line in text.lines() {
            if let Some(id) = line
                .strip_prefix("id = \"ward:")
                .and_then(|rest| rest.strip_suffix('"'))
            {
                ids.insert(id.to_owned());
            }
        }
    }
    ids
}

/// Every case under `<resources>/rules` and `<resources>/build-policy`. `filter` keeps the cases
/// whose rule contains the text.
pub fn discover(resources: &Path, filter: Option<&str>) -> (Vec<Case>, Vec<Skipped>) {
    let (mut cases, mut skipped) = (Vec::new(), Vec::new());
    let examples = example_rules(resources);
    let typed = java_typed_rules(resources);
    for language in subdirs(&resources.join("rules")) {
        for rule in subdirs(&language) {
            let id = format!("{}/{}", file_name(&language), file_name(&rule));
            if examples.contains(&id) {
                skipped.push(Skipped {
                    rule: id,
                    reason: TEST_ONLY,
                });
                continue;
            }
            rule_cases(&file_name(&language), &rule, &typed, &mut cases, &mut skipped);
        }
    }
    build_cases(&resources.join("build-policy"), &mut cases, &mut skipped);
    if let Some(text) = filter {
        cases.retain(|c| c.rule.contains(text));
        skipped.retain(|s| s.rule.contains(text));
    }
    (cases, skipped)
}

fn project_files(case: &Case, dir: &Path) -> Result<(), String> {
    for (relative, from) in &case.files {
        let to = dir.join(relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    for (relative, text) in &case.generated {
        fs::write(dir.join(relative), text).map_err(|e| e.to_string())?;
    }
    let mut toml = ward_toml(&[(case.gate.name(), case.gate.name())]);
    if case.gate == Gate::OpenApi {
        toml.push_str("spec = \"openapi.yaml\"\n");
    }
    fs::write(dir.join("ward.toml"), toml).map_err(|e| e.to_string())?;
    let select = match case.gate {
        Gate::Secrets => "version = 1\n".to_owned(),
        _ => format!(
            "version = 1\n[select]\npreset = \"none\"\nlanguages = [\"{}\"]\ninclude = [\"{}.{}\"]\n",
            case.group, case.group, case.name
        ),
    };
    let select = if case.gate == Gate::BuildPolicy {
        format!(
            "version = 1\n[select]\npreset = \"none\"\ninclude = [\"build.{}\"]\n",
            case.name
        )
    } else {
        select
    };
    let table = if case.options.trim().is_empty() || case.gate == Gate::Secrets {
        String::new()
    } else {
        format!("[rules.{}.{}]\n{}", case.group, case.name, case.options)
    };
    let target = case.target.as_ref().map_or_else(String::new, |line| {
        format!("[target-version]\n{line}\n")
    });
    fs::write(dir.join("ward-rules.toml"), format!("{select}{target}{table}"))
        .map_err(|e| e.to_string())
}

/// The places the program reports for the rule of `case` in a `ward check --format json`
/// document, each with `:low` when its certainty is low.
pub fn positions(json: &str, case: &Case) -> Result<Vec<String>, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| {
        format!(
            "not JSON ({e}): {}",
            json.chars().take(120).collect::<String>()
        )
    })?;
    let wanted = match case.gate {
        Gate::BuildPolicy => format!("ward:build/{}", case.name),
        _ => format!("ward:{}/{}", case.group, case.name),
    };
    let mut found = Vec::new();
    let checks = value["checks"]
        .as_array()
        .ok_or_else(|| value["error"].to_string())?;
    for check in checks {
        if check["status"] == "EXECUTION_ERROR" {
            return Err(format!("execution error: {}", check["summary"]));
        }
        // The fixture tests apply no `noqa` or `eslint-disable`, so what the project suppressed
        // is reported as the engine reports it.
        let listed = ["findings", "suppressedByProject"]
            .into_iter()
            .filter_map(|key| check[key].as_array());
        for finding in listed.flatten() {
            if finding["rule"] != wanted.as_str() {
                continue;
            }
            let file = finding["file"].as_str().unwrap_or("");
            if case.group == "java" && reported_at_the_sink(finding) {
                continue;
            }
            if case.other_files.contains(file)
                || case.generated.iter().any(|(name, _)| name == file)
            {
                continue;
            }
            let low = finding["certainty"] == "low";
            let line = finding["line"].as_u64().unwrap_or(0);
            let place = match case.gate {
                Gate::BuildPolicy => format!("{file}:{line}"),
                _ => format!("{line}:{}", finding["column"].as_u64().unwrap_or(0)),
            };
            found.push(if low { format!("{place}{LOW}") } else { place });
        }
    }
    Ok(found)
}

const LOW: &str = ":low";

/// Whether the finding is the one a run that knows the project adds at the line of a sink, for a
/// flow it also reports at the call that passes the value. The Java fixture test gives the engine
/// one file and no project, so `expected.txt` lists the call alone.
fn reported_at_the_sink(finding: &Value) -> bool {
    finding["path"][0]["message"]
        .as_str()
        .is_some_and(|message| message.contains(" (passed by "))
}

/// The reported places as the reading of the case compares them with its expected lines.
fn compared(case: &Case, found: &[String]) -> Vec<String> {
    match case.reading {
        Reading::Exact => found.to_vec(),
        Reading::HighOnly => found.iter().filter(|line| !line.ends_with(LOW)).cloned().collect(),
        Reading::AnyOnPlain => found
            .iter()
            .map(|line| match line.strip_suffix(LOW) {
                Some(place) if !case.expected.contains(line) => place.to_owned(),
                _ => line.clone(),
            })
            .collect(),
    }
}

/// The places that are reported with another certainty than the one expected, one line each. A
/// place that occurs several times is judged by how many of its findings are low.
fn wrong_certainties(expected: &[String], found: &[String]) -> Vec<String> {
    let by_place = |list: &[String]| {
        let mut places: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
        for line in list {
            let (place, certainty) = match line.strip_suffix(LOW) {
                Some(place) => (place, "low"),
                None => (line.as_str(), "high"),
            };
            places.entry(place.to_owned()).or_default().push(certainty);
        }
        places.values_mut().for_each(|certainties| certainties.sort_unstable());
        places
    };
    let reported = by_place(found);
    by_place(expected)
        .into_iter()
        .filter_map(|(place, wanted)| {
            let got = reported.get(&place)?;
            (got.len() == wanted.len() && *got != wanted).then(|| {
                format!(
                    "{place}: expected {} certainty, found {} certainty",
                    wanted.join(" and "),
                    got.join(" and ")
                )
            })
        })
        .collect()
}

/// A fixture whose findings differ from `expected.txt`.
#[derive(Debug)]
pub struct Mismatch {
    pub rule: String,
    pub label: String,
    pub expected: Vec<String>,
    pub found: Result<Vec<String>, String>,
    /// What the reading of the case compares of `found`.
    judged: Vec<String>,
}

pub fn run_case(ward: &Ward, case: &Case) -> Option<Mismatch> {
    let found = Scratch::new("fixture")
        .map_err(|e| e.to_string())
        .and_then(|scratch| {
            project_files(case, scratch.path())?;
            let json = ward.check_json(
                scratch.path(),
                &["--gate", case.gate.name(), "--severity", "info"],
            )?;
            positions(&json, case)
        });
    let judged = found
        .as_ref()
        .map_or_else(|_| Vec::new(), |positions| compared(case, positions));
    if found.is_ok() && same_positions(&judged, &case.expected) {
        return None;
    }
    Some(Mismatch {
        rule: case.rule.clone(),
        label: case.label.clone(),
        expected: case.expected.clone(),
        found,
        judged,
    })
}

/// The report order is the CLI's, not the engine's: positions are compared as sorted lists.
fn same_positions(found: &[String], expected: &[String]) -> bool {
    let sorted = |list: &[String]| {
        let mut copy = list.to_vec();
        copy.sort();
        copy
    };
    sorted(found) == sorted(expected)
}

/// Runs every case and prints the mismatches per rule. Returns whether all fixtures agree.
pub fn run(
    ward: &Ward,
    resources: &Path,
    filter: Option<&str>,
    intended: &[Intended],
    jobs: usize,
    out: &mut dyn Write,
) -> bool {
    let (cases, skipped) = discover(resources, filter);
    let results = parallel(&cases, jobs, |case| run_case(ward, case));
    let (listed, unlisted): (Vec<Mismatch>, Vec<Mismatch>) = results
        .into_iter()
        .flatten()
        .partition(|m| m.found.is_ok() && entry_of(intended, m).is_some());
    for m in &listed {
        let reason = entry_of(intended, m).map_or("", |e| e.reason.as_str());
        say!(out, "intended: {} {}: {reason}", m.rule, m.label);
    }
    let stale = stale_entries(intended, &cases, &listed);
    for entry in &stale {
        say!(out, "listed but no longer different: {} {}", entry.project, entry.location);
    }
    let mut by_rule: BTreeMap<String, Vec<Mismatch>> = BTreeMap::new();
    for mismatch in unlisted {
        by_rule
            .entry(mismatch.rule.clone())
            .or_default()
            .push(mismatch);
    }
    for (rule, mismatches) in &by_rule {
        say!(out, "{rule}");
        for m in mismatches {
            match &m.found {
                Ok(found) => {
                    say!(
                        out,
                        "  {}: expected {:?}, found {:?}",
                        m.label,
                        m.expected,
                        found
                    );
                    for line in wrong_certainties(&m.expected, &m.judged) {
                        say!(out, "    {line}");
                    }
                }
                Err(error) => say!(out, "  {}: cannot analyse: {error}", m.label),
            }
        }
    }
    let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
    for s in &skipped {
        *reasons.entry(s.reason).or_default() += 1;
    }
    for (reason, count) in reasons {
        say!(out, "skipped {count} rule(s): {reason}");
    }
    say!(
        out,
        "fixtures: {} analysed, {} rule(s) with a mismatch, {} rule(s) skipped",
        cases.len(),
        by_rule.len(),
        skipped.len()
    );
    by_rule.is_empty() && stale.is_empty()
}

/// The intended-difference entry for a mismatch: `<rule> | <case label> | <reason>`.
fn entry_of<'a>(intended: &'a [Intended], mismatch: &Mismatch) -> Option<&'a Intended> {
    intended
        .iter()
        .find(|e| e.project == mismatch.rule && e.location == mismatch.label)
}

/// Entries whose case ran in this call and no longer differs, so the list stays honest.
fn stale_entries<'a>(intended: &'a [Intended], cases: &[Case], listed: &[Mismatch]) -> Vec<&'a Intended> {
    intended
        .iter()
        .filter(|e| cases.iter().any(|c| c.rule == e.project && c.label == e.location))
        .filter(|e| !listed.iter().any(|m| m.rule == e.project && m.label == e.location))
        .collect()
}

#[cfg(test)]
mod tests;
