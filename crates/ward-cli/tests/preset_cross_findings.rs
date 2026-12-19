//! #1257: the code that satisfies one preset rule must not violate another. The `passing` and
//! `violating` fixtures of every rule of the `strict` preset go into one project per language and
//! the preset runs over it. A finding of rule B on the passing fixture of rule A, that B does not
//! also report on A's violating fixture, says the right code for A is wrong for B. A snippet often
//! shows more than its own rule, so one direction alone is mostly incidental (over 11,000 such
//! pairs); a pair that holds both ways (A's passing code violates B and B's passing code violates A)
//! is the signal that no code satisfies both, and that is what this test holds.
//!
//! The committed baseline `testdata/presets/cross-findings/<language>.txt` lists `A | B | reason`
//! for the pairs known when the check was added (`unreviewed` is the reason of a pair nobody has
//! judged yet). The test fails for a pair that is not in it and for a baseline pair that no longer
//! occurs, so the list only shrinks and a new preset rule is judged against the others before it
//! ships. For a new pair: fix the passing fixtures so each is clean for the other rule, or, when no
//! code satisfies both, list the pair in `crates/ward-analysis-engine/resources/rule-conflicts.txt`
//! with one side out of the preset, or give the reason the two are compatible in the baseline.
//! `WARD_CROSS_FINDINGS_WRITE=1` rewrites a language's baseline, keeping the reasons of the pairs
//! that remain and marking the new ones `unreviewed`.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use ward_analysis_engine::domain::rule::RulePreset;
use ward_cli::infrastructure::analysis::bundled_catalog;

const HEADER: &str = "# Pairs `A | B | reason` (A < B): the passing fixture of each preset rule is reported by the other (#1257).\n# Fix the fixtures, list a real contradiction in rule-conflicts.txt, or give the reason the pair is compatible.\n";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn baseline_file(language: &str) -> PathBuf {
    repository().join("testdata/presets/cross-findings").join(format!("{language}.txt"))
}

/// The committed pairs with their reasons.
fn committed(language: &str) -> BTreeMap<(String, String), String> {
    let text = fs::read_to_string(baseline_file(language)).unwrap_or_default();
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| {
            let mut parts = line.splitn(3, " | ");
            let (first, second, reason) = (parts.next().expect("first"), parts.next().expect("second"), parts.next().expect("reason"));
            ((first.to_owned(), second.to_owned()), reason.to_owned())
        })
        .collect()
}

/// A rule of the preset with its fixture `kind` (`passing` or `violating`): the rule name and the path.
fn fixtures_of(kind: &str, language: &str, extensions: &[&str]) -> Vec<(String, PathBuf)> {
    let (rules, errors) = bundled_catalog();
    assert!(errors.is_empty(), "{errors:?}");
    let prefix = format!("ward:{language}/");
    let mut found: Vec<(String, PathBuf)> = rules
        .iter()
        .filter(|rule| rule.id().starts_with(&prefix) && RulePreset::Strict.selects(rule))
        .filter_map(|rule| {
            let name = &rule.id()[prefix.len()..];
            let dir = repository().join("testdata/rules").join(language).join(name);
            extensions.iter().map(|extension| dir.join(format!("{kind}.{extension}"))).find(|path| path.is_file()).map(|path| (name.to_owned(), path))
        })
        .collect();
    found.sort();
    found
}

/// The pairs the strict preset finds over the passing fixtures of `language`.
fn found_pairs(language: &str, extensions: &[&str]) -> BTreeSet<(String, String)> {
    let dir = std::env::temp_dir().join(format!("ward-cross-findings-{language}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for kind in ["passing", "violating"] {
        for (name, fixture) in fixtures_of(kind, language, extensions) {
            let target = dir.join("fixtures").join(&name).join(kind).join(fixture.file_name().expect("file name"));
            fs::create_dir_all(target.parent().expect("parent")).expect("create");
            fs::copy(&fixture, target).expect("copy");
        }
    }
    fs::write(dir.join("ward.toml"), "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n").expect("ward.toml");
    fs::write(dir.join("ward-rules.toml"), format!("version = 1\n\n[select]\npreset = \"strict\"\nlanguages = [\"{language}\"]\n")).expect("ward-rules.toml");
    let out = Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--format", "json", "--max-findings", "0"]).current_dir(&dir).output().expect("run ward");
    let stdout = String::from_utf8(out.stdout).expect("utf-8");
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("JSON: {stdout}\n{}", String::from_utf8_lossy(&out.stderr)));
    let _ = fs::remove_dir_all(&dir);
    let mut on_passing = BTreeSet::new();
    let mut on_violating = BTreeSet::new();
    for finding in report["checks"].as_array().expect("checks").iter().flat_map(|check| check["findings"].as_array().into_iter().flatten()) {
        if finding["confidence"].as_str() == Some("low") {
            continue;
        }
        let file = finding["file"].as_str().unwrap_or_default().replace('\\', "/");
        let rule = finding["rule"].as_str().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_owned();
        let mut parts = file.split("fixtures/").nth(1).unwrap_or_default().split('/');
        let (fixture, kind) = (parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default());
        if fixture.is_empty() || fixture == rule {
            continue;
        }
        if kind == "passing" {
            on_passing.insert((fixture, rule));
        } else {
            on_violating.insert((fixture, rule));
        }
    }
    let directed: BTreeSet<(String, String)> = on_passing.difference(&on_violating).cloned().collect();
    // One direction is mostly a snippet that shows more than its own rule; the pair that holds both
    // ways is the one that says no code satisfies both.
    directed.iter().filter(|(first, second)| first < second && directed.contains(&(second.clone(), first.clone()))).cloned().collect()
}

fn check(language: &str, extensions: &[&str]) {
    let found = found_pairs(language, extensions);
    let known = committed(language);
    if std::env::var("WARD_CROSS_FINDINGS_WRITE").is_ok_and(|value| value == "1") {
        let rows: String = found.iter().map(|pair| format!("{} | {} | {}\n", pair.0, pair.1, known.get(pair).map_or("unreviewed", String::as_str))).collect();
        fs::create_dir_all(baseline_file(language).parent().expect("parent")).expect("create");
        fs::write(baseline_file(language), format!("{HEADER}{rows}")).expect("write the baseline");
        return;
    }
    let new: Vec<String> = found.iter().filter(|pair| !known.contains_key(*pair)).map(|(first, second)| format!("{first} | {second}")).collect();
    let stale: Vec<String> = known.keys().filter(|pair| !found.contains(*pair)).map(|(first, second)| format!("{first} | {second}")).collect();
    assert!(
        new.is_empty() && stale.is_empty(),
        "{language}: the passing code of each rule of a pair violates the other.\nnew pairs (judge them: see the header of preset_cross_findings.rs):\n{}\nstale baseline pairs (remove them from {}):\n{}",
        new.join("\n"),
        baseline_file(language).display(),
        stale.join("\n")
    );
}

#[test]
fn the_passing_code_of_a_java_preset_rule_violates_no_other_preset_rule() {
    check("java", &["java"]);
}

#[test]
fn the_passing_code_of_a_kotlin_preset_rule_violates_no_other_preset_rule() {
    check("kotlin", &["kt"]);
}

#[test]
fn the_passing_code_of_a_typescript_preset_rule_violates_no_other_preset_rule() {
    check("typescript", &["ts", "tsx"]);
}

#[test]
fn the_passing_code_of_a_javascript_preset_rule_violates_no_other_preset_rule() {
    check("javascript", &["js", "jsx", "mjs", "cjs"]);
}

#[test]
fn the_passing_code_of_a_python_preset_rule_violates_no_other_preset_rule() {
    check("python", &["py"]);
}

#[test]
fn the_passing_code_of_a_swift_preset_rule_violates_no_other_preset_rule() {
    check("swift", &["swift"]);
}

#[test]
fn the_passing_code_of_a_rust_preset_rule_violates_no_other_preset_rule() {
    check("rust", &["rs"]);
}

#[test]
fn the_passing_code_of_a_csharp_preset_rule_violates_no_other_preset_rule() {
    check("csharp", &["cs"]);
}
