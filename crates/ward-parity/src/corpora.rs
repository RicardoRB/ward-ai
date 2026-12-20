//! Check 2: per-rule finding counts over the pinned corpora, against the committed reports.
//!
//! The archives come from `corpus/fetch-corpora.sh <archives.txt> <cache> <out>`, which checks
//! their hashes. The harness unpacks each project named in a report into `<work>/<name>`, runs
//! the `ward` gate with exactly the rules the report lists, and counts distinct `file:line`
//! places per rule, as `CorpusLabels.places` does.

use crate::run::{Scratch, Ward, say, ward_toml};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;

/// A corpus report: `(key, report file, archive group)`.
pub const CORPORA: [(&str, &str, &str); 7] = [
    ("java", "java-corpus-report.txt", "java"),
    ("kotlin", "kotlin-corpus-report.txt", "kotlin"),
    ("swift", "swift-corpus-report.txt", "swift"),
    ("python", "python-corpus-report.txt", "python"),
    ("flask", "flask-corpus-report.txt", "flask"),
    ("got", "got-report.txt", "got"),
    ("juice", "juice-shop-report.txt", "juice"),
];

/// What a committed report says: the projects and the finding count of each rule that ran.
#[derive(Debug, PartialEq, Default)]
pub struct Report {
    pub projects: Vec<String>,
    /// Archive hashes of the header lines; they name the projects of reports with no name.
    pub hashes: Vec<String>,
    pub counts: BTreeMap<String, u64>,
}

pub fn parse_report(text: &str) -> Report {
    let mut report = Report::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# ") {
            if let Some((_, tail)) = rest.split_once("sha-256 ") {
                let hash: String = tail.chars().take_while(char::is_ascii_hexdigit).collect();
                report.hashes.push(hash);
            }
            if let Some(name) = rest
                .split_once(", archive sha-256 ")
                .and_then(|(head, _)| head.split_whitespace().next())
            {
                report.projects.push(name.to_owned());
            }
        } else if line.starts_with("ward:") {
            let parts: Vec<&str> = line.split(" | ").collect();
            let count = parts
                .get(1)
                .and_then(|p| p.strip_prefix("findings "))
                .and_then(|c| c.parse().ok());
            if let (Some(count), Some(rule)) = (count, parts.first()) {
                report.counts.insert((*rule).to_owned(), count);
            }
        }
    }
    report
}

/// `ward:java/method-length` as `java.method-length`, the name `ward-rules.toml` uses.
pub fn config_id(rule: &str) -> Option<String> {
    rule.strip_prefix("ward:")
        .map(|rest| rest.replacen('/', ".", 1))
}

/// Distinct `file:line` places per rule in a `ward check --format json` document.
pub fn counts(json: &str) -> Result<BTreeMap<String, u64>, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| {
        format!(
            "not JSON ({e}): {}",
            json.chars().take(120).collect::<String>()
        )
    })?;
    let checks = value["checks"]
        .as_array()
        .ok_or_else(|| value["error"].to_string())?;
    let mut places: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for check in checks {
        if check["status"] == "EXECUTION_ERROR" {
            return Err(format!("execution error: {}", check["summary"]));
        }
        for finding in check["findings"].as_array().into_iter().flatten() {
            let rule = finding["rule"].as_str().unwrap_or("").to_owned();
            let place = format!(
                "{}:{}",
                finding["file"].as_str().unwrap_or(""),
                finding["line"]
            );
            places.entry(rule).or_default().insert(place);
        }
    }
    Ok(places
        .into_iter()
        .map(|(rule, set)| (rule, set.len() as u64))
        .collect())
}

/// One line per rule whose count differs; empty when the counts are identical.
pub fn differences(expected: &BTreeMap<String, u64>, found: &BTreeMap<String, u64>) -> Vec<String> {
    let mut lines = Vec::new();
    for (rule, want) in expected {
        let got = found.get(rule).copied().unwrap_or(0);
        if got != *want {
            lines.push(format!("{rule} | findings {want} | candidate {got}"));
        }
    }
    for (rule, got) in found
        .iter()
        .filter(|(rule, _)| !expected.contains_key(*rule))
    {
        lines.push(format!("{rule} | not in the report | candidate {got}"));
    }
    lines
}

/// The fields a manifest line needs here: group, name and hash.
const MANIFEST_FIELDS: usize = 3;

/// The projects of `group` in the manifest `archives.txt` (`group name sha256 url`) whose hash is listed.
pub fn names_for_hashes(manifest: &str, group: &str, hashes: &[String]) -> Vec<String> {
    manifest
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|f| f.len() >= MANIFEST_FIELDS && f[0] == group && hashes.iter().any(|h| h == f[2]))
        .map(|f| f[1].to_owned())
        .collect()
}

fn unpack(archives: &Path, group: &str, name: &str, to: &Path) -> Result<(), String> {
    let archive = archives
        .join("archives")
        .join(group)
        .join(format!("{name}.tar.gz"));
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .args(["--strip-components=1", "-C"])
        .arg(to)
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("cannot unpack {}", archive.display()))
    }
}

fn one(
    ward: &Ward,
    reference: Option<&Ward>,
    archives: &Path,
    reports: &Path,
    key: &str,
    file: &str,
    group: &str,
) -> Result<Vec<String>, String> {
    let report =
        parse_report(&fs::read_to_string(reports.join(file)).map_err(|e| format!("{file}: {e}"))?);
    let scratch = Scratch::new(key).map_err(|e| e.to_string())?;
    // Reports without a project name give only the archive hash: the manifest maps it to a name.
    let mut names = report.projects;
    if let Some(manifest) = reports
        .parent()
        .and_then(|resources| fs::read_to_string(resources.join("corpus/archives.txt")).ok())
    {
        for name in names_for_hashes(&manifest, group, &report.hashes) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    if names.is_empty() {
        return Err("no project named in the report or found by its archive hash".to_owned());
    }
    for name in &names {
        unpack(archives, group, name, &scratch.path().join(name))?;
    }
    let include: Vec<String> = report
        .counts
        .keys()
        .filter_map(|rule| config_id(rule))
        .map(|id| format!("\"{id}\""))
        .collect();
    fs::write(
        scratch.path().join("ward.toml"),
        ward_toml(&[("ward", "ward")]),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        scratch.path().join("ward-rules.toml"),
        format!(
            "version = 1\n[select]\npreset = \"none\"\ninclude = [{}]\n",
            include.join(", ")
        ),
    )
    .map_err(|e| e.to_string())?;
    let args = ["--gate", "ward", "--jobs", "auto", "--severity", "info"];
    // The reports come from the engine API of the Java smoke tests; the CLI also resolves across
    // files, so the reference program on the same tree is the exact baseline when it is given.
    let expected = match reference {
        Some(jar) => {
            let counts = counts(&jar.check_json(scratch.path(), &args)?)?;
            let cache = scratch.path().join(".ward");
            if cache.exists() {
                fs::remove_dir_all(&cache).map_err(|e| e.to_string())?;
            }
            counts
        }
        None => report.counts,
    };
    let json = ward.check_json(scratch.path(), &args)?;
    Ok(differences(&expected, &counts(&json)?))
}

/// Runs the corpora (`only` limits to one key) and prints the rules whose counts differ.
pub fn run(
    ward: &Ward,
    reference: Option<&Ward>,
    archives: &Path,
    reports: &Path,
    only: Option<&str>,
    out: &mut dyn Write,
) -> bool {
    let mut ok = true;
    for (key, file, group) in CORPORA
        .iter()
        .filter(|(key, _, _)| only.is_none_or(|o| o == *key))
    {
        match one(ward, reference, archives, reports, key, file, group) {
            Ok(lines) if lines.is_empty() => {
                say!(out, "OK        {key}: per-rule counts identical")
            }
            Ok(lines) => {
                ok = false;
                say!(out, "DIFFERENT {key}: {} rule(s)", lines.len());
                lines.iter().for_each(|line| say!(out, "  {line}"));
            }
            Err(error) => {
                ok = false;
                say!(out, "FAILED    {key}: {error}");
            }
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "# got v16 (MIT) against rules.\n# got v16.2.0, archive sha-256 e562.\nfiles 96 | not analysed 0\nward:javascript/line-length | findings 3 | labelled 3 | tp 3 | fp 0 | un 0\nward:java/x | not run\n";

    #[test]
    fn reads_projects_and_counts() {
        let report = parse_report(REPORT);
        assert_eq!(report.projects, vec!["got"]);
        assert_eq!(report.counts.get("ward:javascript/line-length"), Some(&3));
        assert_eq!(report.counts.len(), 1);
    }

    #[test]
    fn reads_the_hash_of_a_report_without_a_project_name() {
        let report = parse_report("# Archive sha-256 ab12cd.\n# got v16, archive sha-256 ff00.\n");
        assert_eq!(report.hashes, vec!["ab12cd", "ff00"]);
        assert_eq!(report.projects, vec!["got"]);
        let manifest = "python healthchecks ab12cd http://x\npython fastapi-template 9999 http://y\nflask ctfd ab12cd http://z\n";
        assert_eq!(
            names_for_hashes(manifest, "python", &report.hashes),
            vec!["healthchecks"]
        );
    }

    #[test]
    fn config_ids_use_a_dot() {
        assert_eq!(config_id("ward:java/a-b").as_deref(), Some("java.a-b"));
    }

    #[test]
    fn counts_distinct_places() {
        let json = r#"{"checks":[{"status":"FAILED","findings":[{"rule":"r","file":"a","line":1,"column":1},{"rule":"r","file":"a","line":1,"column":9},{"rule":"r","file":"a","line":2}]}]}"#;
        assert_eq!(counts(json).unwrap().get("r"), Some(&2));
    }

    #[test]
    fn names_each_rule_with_another_count() {
        let want = BTreeMap::from([("a".to_owned(), 2), ("b".to_owned(), 1)]);
        let got = BTreeMap::from([("a".to_owned(), 2), ("c".to_owned(), 4)]);
        assert_eq!(
            differences(&want, &got),
            vec![
                "b | findings 1 | candidate 0",
                "c | not in the report | candidate 4"
            ]
        );
    }
}
