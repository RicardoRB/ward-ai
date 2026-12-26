//! Check 1: every rule and build-policy fixture, analysed through the program's own CLI.
//!
//! The entry point is a throwaway project: the fixture file is copied in under the name the rule
//! sees, `ward.toml` enables one gate, `ward-rules.toml` selects the one rule (with the options of
//! the fixture case), and `ward check --format json --max-findings 0 --gate <gate>` reports.
//! Only the findings of that rule are compared with `expected.txt`.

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
    /// With companion files, only the findings on the fixture file count (as in the JUnit run).
    only_file: Option<String>,
    options: String,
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
const SWIFT_MANIFEST: &str = "// swift-tools-version:6.0\nimport PackageDescription\nlet package = Package(name: \"Fixture\")\n";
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

/// The path the rule sees: `filename-<base>.txt`, else `filename.txt`, else the file's name.
fn unit_name(dir: &Path, base: &str, file: &Path, language: &str) -> String {
    for name in [format!("filename-{base}.txt"), "filename.txt".to_owned()] {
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

/// The suffixes of the fixture variants of a rule: none, then one for each `violating-<case>` file.
fn variant_suffixes(dir: &Path) -> Vec<String> {
    let mut extra: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| file_name(&e.path()))
                .filter(|n| n.starts_with("violating-"))
                .filter_map(|n| {
                    n.split('.')
                        .next()
                        .map(|s| s["violating".len()..].to_owned())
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

/// The files that go with a fixture besides its own: the project tree and the `violating_*` companions.
fn tree_and_companions(dir: &Path, kind: &str) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    let project = if kind == "passing" && dir.join("passing-project").is_dir() {
        "passing-project"
    } else {
        "project"
    };
    tree_files(&dir.join(project), Path::new(""), &mut files);
    for companion in fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
        let n = file_name(&companion.path());
        if n.starts_with("violating_") {
            files.push((n, companion.path()));
        }
    }
    files
}

fn gate_of(language: &str) -> Gate {
    match language {
        "secrets" => Gate::Secrets,
        "openapi" => Gate::OpenApi,
        _ => Gate::Rules,
    }
}

/// The cases of `rules/<language>/<name>`: every `violating[-case]` and its `passing[-case]`.
fn rule_cases(language: &str, dir: &Path, cases: &mut Vec<Case>, skipped: &mut Vec<Skipped>) {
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
            let mut files = tree_and_companions(dir, kind);
            // knip rules report on the project's package.json, not on the unit file.
            let only_file = (!files.is_empty() && !name.starts_with("knip-")).then(|| unit.clone());
            files.push((unit, file));
            let expected = if kind == "violating" {
                read_lines(&dir.join(format!("expected{suffix}.txt")))
            } else {
                Vec::new()
            };
            cases.push(Case {
                gate: gate_of(language),
                rule: rule.clone(),
                label: base,
                group: language.to_owned(),
                name: name.clone(),
                files,
                only_file,
                generated: if language == "swift" {
                    vec![("Package.swift".to_owned(), SWIFT_MANIFEST.to_owned())]
                } else {
                    Vec::new()
                },
                options: options.clone(),
                expected,
            });
        }
    }
}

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
                    only_file: None,
                    generated: Vec::new(),
                    options,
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
            rule_cases(&file_name(&language), &rule, &mut cases, &mut skipped);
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
    fs::write(dir.join("ward-rules.toml"), format!("{select}{table}")).map_err(|e| e.to_string())
}

/// The positions the program reports for `rule_id` in a `ward check --format json` document.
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
        for finding in check["findings"].as_array().into_iter().flatten() {
            if finding["rule"] != wanted.as_str() {
                continue;
            }
            let file = finding["file"].as_str().unwrap_or("");
            if case.only_file.as_deref().is_some_and(|only| only != file)
                || case.generated.iter().any(|(name, _)| name == file)
            {
                continue;
            }
            let line = finding["line"].as_u64().unwrap_or(0);
            found.push(match case.gate {
                Gate::BuildPolicy => format!("{file}:{line}"),
                _ => format!("{line}:{}", finding["column"].as_u64().unwrap_or(0)),
            });
        }
    }
    Ok(found)
}

/// A fixture whose findings differ from `expected.txt`.
#[derive(Debug)]
pub struct Mismatch {
    pub rule: String,
    pub label: String,
    pub expected: Vec<String>,
    pub found: Result<Vec<String>, String>,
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
    match &found {
        Ok(positions) if same_positions(positions, &case.expected) => None,
        _ => Some(Mismatch {
            rule: case.rule.clone(),
            label: case.label.clone(),
            expected: case.expected.clone(),
            found,
        }),
    }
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
                Ok(found) => say!(
                    out,
                    "  {}: expected {:?}, found {:?}",
                    m.label,
                    m.expected,
                    found
                ),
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
mod tests {
    use super::*;

    // Tests run in parallel, so each call gets its own folder.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn tree(name: &str) -> PathBuf {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("ward-parity-fx-{}-{n}-{name}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean");
        }
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, relative: &str, text: &str) {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn resources() -> PathBuf {
        let dir = tree("resources");
        put(&dir, "rules/java/a/violating.java", "class A {}");
        put(&dir, "rules/java/a/passing.java", "class B {}");
        put(&dir, "rules/java/a/expected.txt", "1:1\n\n");
        put(&dir, "rules/java/a/violating-small.java", "class C {}");
        put(&dir, "rules/java/a/expected-small.txt", "2:2\n");
        put(&dir, "rules/java/a/options-small.toml", "max = 3\n");
        put(
            &dir,
            "rules/java/a/filename-violating-small.txt",
            "src/C.java\nignored\n",
        );
        put(&dir, "rules/java/a/project/pom.xml", "<project/>");
        put(&dir, "rules/java/typed/violating.java", "class T {}");
        put(&dir, "rules/java/typed/types.json", "{}");
        put(&dir, "rules/python/g/violating.py", "x = 1");
        put(&dir, "rules/python/g/violating_other.py", "y = 2");
        put(&dir, "rules/python/g/expected.txt", "1:1\n");
        put(&dir, "rules/swift/s/violating.swift", "struct S {}");
        put(&dir, "rules/swift/s/expected.txt", "1:1\n");
        put(&dir, "rules/android/m/violating.xml", "<manifest/>");
        put(&dir, "rules/android/m/expected.txt", "1:1\n");
        put(&dir, "rules/openapi/o/violating.yaml", "openapi: 3.0.3");
        put(&dir, "rules/openapi/o/expected.txt", "1:1\n");
        put(&dir, "rules/secrets/k/violating.txt", "fake");
        put(&dir, "rules/secrets/k/expected.txt", "1:1\n");
        put(
            &dir,
            "rules/java/passing-project/passing.java",
            "class P {}",
        );
        put(
            &dir,
            "rules/java/passing-project/passing-project/x.java",
            "class X {}",
        );
        put(&dir, "rules/java/passing-project/expected.txt", "");
        put(
            &dir,
            "build-policy/node/minimum-build-tool-version/violating/package.json",
            "{}",
        );
        put(
            &dir,
            "build-policy/node/minimum-build-tool-version/violating/options.txt",
            "pnpm=9.0\nretries=2\nflag=true\n",
        );
        put(
            &dir,
            "build-policy/node/minimum-build-tool-version/violating/expected.txt",
            "package.json:3\n",
        );
        put(
            &dir,
            "build-policy/node/minimum-build-tool-version/passing/package.json",
            "{}",
        );
        put(
            &dir,
            "build-policy/maven-inventory/dependency-convergence/violating/pom.xml",
            "",
        );
        dir
    }

    #[test]
    fn discovers_cases_skips_and_filters() {
        let dir = resources();
        let (cases, skipped) = discover(&dir, None);
        let labels: Vec<String> = cases
            .iter()
            .map(|c| format!("{}:{}", c.rule, c.label))
            .collect();
        assert!(labels.contains(&"java/a:violating".to_owned()));
        assert!(labels.contains(&"java/a:passing".to_owned()));
        assert!(labels.contains(&"java/a:violating-small".to_owned()));
        assert!(labels.contains(&"secrets/k:violating".to_owned()));
        assert!(
            labels.contains(&"build-policy/node/minimum-build-tool-version:passing".to_owned())
        );
        let reasons: Vec<&str> = skipped.iter().map(|s| s.reason).collect();
        assert!(reasons.contains(&NO_TYPE_FACTS) && reasons.contains(&NEEDS_MAVEN));
        let (only, none) = discover(&dir, Some("python/"));
        assert!(only.iter().all(|c| c.rule.starts_with("python/")) && none.is_empty());
    }

    #[test]
    fn the_project_of_a_case_has_its_files_config_and_options() {
        let dir = resources();
        let (cases, _) = discover(&dir, Some("java/a"));
        let small = cases.iter().find(|c| c.label == "violating-small").unwrap();
        let work = tree("work");
        project_files(small, &work).unwrap();
        assert!(work.join("src/C.java").is_file() && work.join("pom.xml").is_file());
        let rules = fs::read_to_string(work.join("ward-rules.toml")).unwrap();
        assert!(
            rules.contains("include = [\"java.a\"]") && rules.contains("[rules.java.a]\nmax = 3")
        );
        assert_eq!(small.expected, vec!["2:2"]);
        assert_eq!(small.only_file.as_deref(), Some("src/C.java"));
    }

    #[test]
    fn language_specific_setup() {
        let dir = resources();
        let work = tree("langs");
        for (filter, file, text) in [
            ("swift/s", "Package.swift", "PackageDescription"),
            ("android/m", "AndroidManifest.xml", "manifest"),
            ("openapi/o", "openapi.yaml", "openapi"),
        ] {
            let (cases, _) = discover(&dir, Some(filter));
            project_files(&cases[0], &work).unwrap();
            assert!(
                fs::read_to_string(work.join(file)).unwrap().contains(text),
                "{filter}"
            );
        }
        assert!(
            fs::read_to_string(work.join("ward.toml"))
                .unwrap()
                .contains("spec = \"openapi.yaml\"")
        );
        let (cases, _) = discover(&dir, Some("python/g"));
        assert!(
            cases[0]
                .files
                .iter()
                .any(|(name, _)| name == "violating_other.py")
        );
        let (cases, _) = discover(&dir, Some("secrets/k"));
        project_files(&cases[0], &work).unwrap();
        assert_eq!(
            fs::read_to_string(work.join("ward-rules.toml")).unwrap(),
            "version = 1\n"
        );
    }

    #[test]
    fn build_policy_options_become_toml() {
        assert_eq!(
            build_options("pnpm=9.0\nretries=2\nflag=true\nnoequals\n"),
            "pnpm = \"9.0\"\nretries = 2\nflag = true\n"
        );
        let dir = resources();
        let (cases, _) = discover(&dir, Some("build-policy/node"));
        let violating = cases.iter().find(|c| c.label == "violating").unwrap();
        let work = tree("bp");
        project_files(violating, &work).unwrap();
        let rules = fs::read_to_string(work.join("ward-rules.toml")).unwrap();
        assert!(rules.contains("include = [\"build.minimum-build-tool-version\"]"));
        assert!(rules.contains("[rules.build.minimum-build-tool-version]\npnpm = \"9.0\""));
        assert!(!work.join("expected.txt").exists() && !work.join("options.txt").exists());
    }

    fn case_of(gate: Gate, group: &str, name: &str) -> Case {
        Case {
            gate,
            rule: format!("{group}/{name}"),
            label: "violating".into(),
            group: group.into(),
            name: name.into(),
            files: Vec::new(),
            generated: Vec::new(),
            only_file: Some("A.java".into()),
            options: String::new(),
            expected: Vec::new(),
        }
    }

    #[test]
    fn positions_read_the_rule_of_the_case_only() {
        let json = r#"{"checks":[{"status":"FAILED","findings":[
            {"rule":"ward:java/x","file":"A.java","line":2,"column":3},
            {"rule":"ward:java/x","file":"B.java","line":9,"column":9},
            {"rule":"ward:java/other","file":"A.java","line":5,"column":5},
            {"rule":"ward:build/x","file":"pom.xml","line":4}]}]}"#;
        assert_eq!(
            positions(json, &case_of(Gate::Rules, "java", "x")).unwrap(),
            vec!["2:3"]
        );
        let mut build = case_of(Gate::BuildPolicy, "build", "x");
        build.only_file = None;
        assert_eq!(positions(json, &build).unwrap(), vec!["pom.xml:4"]);
    }

    #[test]
    fn skips_example_rules_and_keeps_project_files_of_knip_rules() {
        let dir = tree("ex");
        put(
            &dir,
            "rules-examples/java.toml",
            "[[rules]]\nid = \"ward:java/example-x\"\n",
        );
        for rule in ["java/example-x", "javascript/knip-dependencies"] {
            put(&dir, &format!("rules/{rule}/violating.txt"), "x");
            put(&dir, &format!("rules/{rule}/project/package.json"), "{}");
        }
        let (cases, skipped) = discover(&dir, None);
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].reason, TEST_ONLY);
        assert!(cases.iter().all(|c| c.name.starts_with("knip-")));
        assert!(cases.iter().all(|c| c.only_file.is_none()));
        let json = r#"{"checks":[{"status":"FAILED","findings":[
            {"rule":"ward:java/x","file":"A.java","line":2,"column":3},
            {"rule":"ward:java/x","file":"Package.swift","line":3,"column":1}]}]}"#;
        let mut case = case_of(Gate::Rules, "java", "x");
        case.generated = vec![("Package.swift".into(), String::new())];
        assert_eq!(positions(json, &case).unwrap(), vec!["2:3"]);
        case.generated = Vec::new();
        case.only_file = None;
        assert_eq!(positions(json, &case).unwrap().len(), 2);
    }

    #[test]
    fn positions_report_an_execution_error_and_bad_output() {
        let case = case_of(Gate::Rules, "java", "x");
        let error = r#"{"checks":[{"status":"EXECUTION_ERROR","summary":"boom"}]}"#;
        assert!(positions(error, &case).unwrap_err().contains("boom"));
        assert!(
            positions("not json", &case)
                .unwrap_err()
                .starts_with("not JSON")
        );
        assert!(
            positions(r#"{"error":"no config"}"#, &case)
                .unwrap_err()
                .contains("no config")
        );
    }

    #[test]
    fn positions_are_compared_sorted() {
        let list = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(same_positions(
            &list(&["2:5", "1:1"]),
            &list(&["1:1", "2:5"])
        ));
        assert!(!same_positions(&list(&["1:1"]), &list(&["1:1", "1:1"])));
    }

    #[test]
    fn a_program_that_cannot_start_is_a_mismatch_that_names_why() {
        let dir = resources();
        let ward = Ward::parse("/nonexistent/ward").unwrap();
        let mut out = Vec::new();
        assert!(!run(&ward, &dir, Some("java/a"), &[], 2, &mut out));
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.contains("cannot analyse: cannot start /nonexistent/ward"),
            "{text}"
        );
        assert!(text.contains("rule(s) with a mismatch"));
    }

    #[test]
    fn a_listed_difference_is_intended_and_a_listed_case_that_agrees_is_stale() {
        let (cases, _) = discover(&resources(), Some("java/a"));
        let entry = |rule: &str, label: &str| Intended {
            project: rule.to_owned(),
            location: label.to_owned(),
            reason: "why".to_owned(),
        };
        let intended = [entry("java/a", "violating"), entry("java/a", "passing"), entry("python/g", "violating")];
        let differing = Mismatch {
            rule: "java/a".to_owned(),
            label: "violating".to_owned(),
            expected: vec!["1:1".to_owned()],
            found: Ok(Vec::new()),
        };
        assert_eq!(entry_of(&intended, &differing).map(|e| e.location.as_str()), Some("violating"));
        let unlisted = Mismatch { label: "violating-small".to_owned(), ..differing };
        assert!(entry_of(&intended, &unlisted).is_none());
        let listed = [Mismatch { label: "violating".to_owned(), ..unlisted }];
        let stale = stale_entries(&intended, &cases, &listed);
        // python/g did not run in this call, so it is not judged; java/a passing ran and agreed.
        assert_eq!(stale.iter().map(|e| (e.project.as_str(), e.location.as_str())).collect::<Vec<_>>(), vec![("java/a", "passing")]);
    }
}
