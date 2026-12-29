//! The live parity runs: the binary's `openapi-lint` check on every implemented OpenAPI rule
//! fixture must give the committed Spectral report (`testdata/parity/spectral-report.txt`), and its
//! `openapi-diff` check on every breaking-change fixture may differ from oasdiff only as
//! `testdata/parity/oasdiff-approximations.txt` lists. `WARD_SPECTRAL_DIR` names a directory
//! whose `node_modules` installs `@stoplight/spectral-cli` 6.17.1 and
//! `@stoplight/spectral-owasp-ruleset` 2.0.1; `WARD_OASDIFF` names the oasdiff 1.37.0 executable;
//! `WARD_PARITY_RECORDED=1` replays the results recorded in the fixtures instead of running the tools; `WARD_PARITY_WRITE=1` rewrites the Spectral report from the run instead of comparing it.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use ward_compat::process::{Env, exec};
use ward_compat::{openapi, testdata, ward_binary};

const RULESET: &str = "ward-parity-ruleset.mjs";
const OASDIFF_ERROR_LEVEL: u64 = 3;

fn directory(parts: &str) -> PathBuf {
    testdata().join(parts)
}

fn names(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display())).map(|e| e.expect("an entry").path()).collect();
    entries.sort();
    entries
}

fn table(path: &Path) -> toml::Table {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The implemented OpenAPI rules that Spectral also has, as `(rule name, Spectral rule id)`.
fn spectral_rules() -> Vec<(String, String)> {
    let mut rules = Vec::new();
    for catalog in ["spectral-oas", "spectral-owasp"] {
        let status = table(&directory(&format!("catalog/status/openapi/{catalog}.toml")));
        let rows = table(&directory(&format!("catalog/{catalog}.toml")));
        for row in rows["rule"].as_array().expect("[[rule]] rows") {
            let name = row["name"].as_str().expect("a name");
            if status.get(name).and_then(toml::Value::as_str) == Some("implemented") {
                let id = row["spectral"].as_array().and_then(|ids| ids.first()).and_then(toml::Value::as_str).expect("a Spectral id");
                rules.push((name.to_owned(), id.to_owned()));
            }
        }
    }
    rules
}

/// One `line:column<TAB>message` for each finding of the Spectral rule `id` on `file`.
fn spectral_reported(install: &Path, id: &str, file: &Path) -> Vec<String> {
    let binary = install.join("node_modules/.bin/spectral");
    let ruleset = install.join(RULESET);
    let args = ["lint", "-r", &ruleset.to_string_lossy(), "-f", "json", "--ignore-unknown-format", &file.to_string_lossy()];
    let run = exec(&binary, &args, install, &Env::new()).expect("exec");
    let results: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|e| panic!("spectral on {}: {e}\n{}\n{}", file.display(), run.stdout, run.stderr));
    results.as_array().expect("an array").iter().filter(|result| result["code"] == id).map(|result| {
        let start = &result["range"]["start"];
        format!("{}:{}\t{}", start["line"].as_u64().unwrap_or(0) + 1, start["character"].as_u64().unwrap_or(0) + 1, result["message"].as_str().unwrap_or(""))
    }).collect()
}

fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

fn positions(lines: &[String]) -> Vec<String> {
    sorted(lines.iter().map(|line| line.split('\t').next().unwrap_or("").to_owned()).collect())
}

/// How the binary differs from Spectral on a case, or empty: `tool-silent` (Spectral reports
/// nothing on the violating fixture), `positions-differ`, `messages-differ`, `tool-extra`
/// (Spectral reports the passing fixture) or `ward-extra` (only the binary reports it).
fn difference(install: &Path, rule: &(String, String), file: &Path) -> &'static str {
    let reported = spectral_reported(install, &rule.1, file);
    let ours = sorted(openapi::lint(&ward_binary().expect("ward_binary"), &format!("ward:openapi/{}", rule.0), file).expect("lint"));
    if file.file_name().is_some_and(|n| n.to_string_lossy().starts_with("passing")) {
        return match (reported.is_empty(), ours.is_empty()) {
            (false, _) => "tool-extra",
            (true, false) => "ward-extra",
            (true, true) => "",
        };
    }
    if reported.is_empty() {
        "tool-silent"
    } else if positions(&reported) != positions(&ours) {
        "positions-differ"
    } else if sorted(reported) != ours {
        "messages-differ"
    } else {
        ""
    }
}

/// The report lines `rule<TAB>case<TAB>difference`, sorted.
fn spectral_report(install: &Path) -> Vec<String> {
    let mut lines = Vec::new();
    for rule in spectral_rules() {
        for file in names(&directory("rules/openapi").join(&rule.0)) {
            let case = file.file_name().expect("a name").to_string_lossy().into_owned();
            if case.starts_with("violating") || case.starts_with("passing") {
                let kind = difference(install, &rule, &file);
                if !kind.is_empty() {
                    lines.push(format!("{}\t{case}\t{kind}", rule.0));
                }
            }
        }
    }
    sorted(lines)
}

#[test]
fn the_binary_gives_the_committed_spectral_parity_report() {
    let Some(install) = ward_compat::selected("WARD_SPECTRAL_DIR") else { return };
    let install = PathBuf::from(install);
    let ruleset = install.join(RULESET);
    fs::write(&ruleset, "import { oas } from '@stoplight/spectral-rulesets';\nimport owasp from '@stoplight/spectral-owasp-ruleset';\nexport default { extends: [[oas, 'all'], owasp] };\n").expect("write the ruleset");
    let lines = spectral_report(&install);
    fs::remove_file(&ruleset).expect("clean up");

    let committed = directory("parity/spectral-report.txt");
    let text = fs::read_to_string(&committed).expect("the committed report");
    if std::env::var("WARD_PARITY_WRITE").is_ok_and(|v| v == "1") {
        let header: String = text.lines().filter(|l| l.starts_with('#')).flat_map(|l| [l, "\n"]).collect();
        fs::write(&committed, header + &lines.iter().flat_map(|l| [l.as_str(), "\n"]).collect::<String>()).expect("write the report");
        return;
    }
    let expected: Vec<String> = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned).collect();
    assert_eq!(lines, expected, "the parity report of the binary against Spectral");
}

/// The error-level results of oasdiff on a pair as `id<TAB>method<TAB>path`.
fn oasdiff_results(oasdiff: &str, folder: &Path) -> BTreeSet<String> {
    let args = ["breaking", "-f", "json", "--fail-on", "ERR", "base.yaml", "revision.yaml"];
    let run = exec(Path::new(oasdiff), &args, folder, &Env::new()).expect("exec");
    if run.stdout.trim().is_empty() {
        return BTreeSet::new();
    }
    let changes: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|e| panic!("oasdiff on {}: {e}\n{}", folder.display(), run.stdout));
    let text = |change: &Value, key: &str| change.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    changes.as_array().expect("an array").iter()
        .filter(|change| change["level"].as_u64() == Some(OASDIFF_ERROR_LEVEL))
        .map(|change| format!("{}\t{}\t{}", text(change, "id"), text(change, "operation"), text(change, "path")))
        .collect()
}

/// The listed differences without their reason: fixture, kind, id, method and path.
fn approximations() -> BTreeSet<String> {
    let text = fs::read_to_string(directory("parity/oasdiff-approximations.txt")).expect("the approximations");
    text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|line| {
        let columns: Vec<&str> = line.split('\t').collect();
        columns[..columns.len() - 1].join("\t")
    }).collect()
}

/// The lines `fixture<TAB>kind<TAB>result` for each result only one side has.
fn differences_between(name: &str, theirs: &BTreeSet<String>, ours: &BTreeSet<String>) -> BTreeSet<String> {
    let only = |a: &BTreeSet<String>, b: &BTreeSet<String>, kind: &str| -> Vec<String> { a.difference(b).map(|r| format!("{name}\t{kind}\t{r}")).collect() };
    [only(theirs, ours, "oasdiff-only"), only(ours, theirs, "ward-only")].concat().into_iter().collect()
}

fn fixture_name(folder: &Path) -> String {
    folder.file_name().expect("a name").to_string_lossy().into_owned()
}

fn breaking_folders() -> Vec<PathBuf> {
    names(&directory("breaking-rules/openapi")).into_iter().filter(|p| p.is_dir()).collect()
}

fn ours(folder: &Path) -> BTreeSet<String> {
    openapi::breaking(&ward_binary().expect("ward_binary"), folder, "revision.yaml").expect("breaking").into_iter().collect()
}

fn assert_listed(differences: &BTreeSet<String>) {
    let listed = approximations();
    let unlisted: Vec<&String> = differences.difference(&listed).collect();
    let gone: Vec<&String> = listed.difference(differences).collect();
    assert!(unlisted.is_empty(), "differences not listed in oasdiff-approximations.txt: {unlisted:#?}");
    assert!(gone.is_empty(), "listed differences that no longer occur: {gone:#?}");
}

#[test]
fn the_binary_has_only_the_listed_differences_from_oasdiff() {
    let Some(oasdiff) = ward_compat::selected("WARD_OASDIFF") else { return };
    let differences = breaking_folders().iter().flat_map(|folder| differences_between(&fixture_name(folder), &oasdiff_results(&oasdiff, folder), &ours(folder))).collect();
    assert_listed(&differences);
}

/// The same comparison against the oasdiff results recorded in each fixture, so the binary side
/// of the live run is checked without installing oasdiff.
#[test]
fn the_binary_has_only_the_listed_differences_from_the_recorded_oasdiff_results() {
    if ward_compat::selected("WARD_PARITY_RECORDED").is_none() {
        return;
    }
    let differences = breaking_folders().iter().flat_map(|folder| {
        let recorded = fs::read_to_string(folder.join("oasdiff.txt")).unwrap_or_default();
        let theirs = recorded.lines().filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
        differences_between(&fixture_name(folder), &theirs, &ours(folder))
    }).collect();
    assert_listed(&differences);
}

/// The binary against the Spectral messages recorded in each fixture: a violating case reports
/// the recorded positions and messages, a passing case nothing.
#[test]
fn the_binary_reports_the_recorded_spectral_messages() {
    if ward_compat::selected("WARD_PARITY_RECORDED").is_none() {
        return;
    }
    let mut wrong = Vec::new();
    for (name, _) in spectral_rules() {
        let folder = directory("rules/openapi").join(&name);
        for file in names(&folder).into_iter().filter(|f| f.extension().is_some_and(|e| e == "yaml")) {
            let case = file.file_name().expect("a name").to_string_lossy().into_owned();
            let suffix = case.trim_start_matches("violating").trim_end_matches(".yaml");
            let recorded = if case.starts_with("violating") { fs::read_to_string(folder.join(format!("messages{suffix}.txt"))).unwrap_or_default() } else { String::new() };
            let expected = sorted(recorded.lines().filter(|l| !l.is_empty()).map(str::to_owned).collect());
            if sorted(openapi::lint(&ward_binary().expect("ward_binary"), &format!("ward:openapi/{name}"), &file).expect("lint")) != expected {
                wrong.push(format!("{name}/{case}"));
            }
        }
    }
    assert!(wrong.is_empty(), "cases whose messages differ from the recorded Spectral ones: {wrong:#?}");
}

#[test]
fn every_implemented_spectral_rule_has_fixture_cases_and_every_breaking_fixture_a_pair() {
    for (name, _) in spectral_rules() {
        let cases = names(&directory("rules/openapi").join(&name));
        assert!(cases.iter().any(|c| c.to_string_lossy().contains("violating")), "violating case of {name}");
    }
    for folder in names(&directory("breaking-rules/openapi")).iter().filter(|p| p.is_dir()) {
        assert!(folder.join("base.yaml").is_file() && folder.join("revision.yaml").is_file(), "{}", folder.display());
    }
}
