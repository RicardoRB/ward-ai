//! Runs the passes of one binary and reads what it reports. Anything that means the binary did not
//! analyse what it was asked to is an error, never an empty result.

use super::passes::{self, Pass};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

/// How many of the last lines of a binary that gave no report are shown.
const LOG_TAIL: usize = 5;

/// What one finding is compared by.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Finding {
    pub file: String,
    pub line: u64,
    pub column: u64,
    pub certainty: String,
    pub severity: String,
    /// The pass that reported it, when not the first.
    pub label: String,
}

/// What one binary reports for a shard.
#[derive(Debug, Default)]
pub struct Results {
    /// Rule id to its findings, each with how often it is reported.
    pub findings: BTreeMap<String, BTreeMap<Finding, usize>>,
    /// The errors of analysing a file, and the files left out.
    pub errors: BTreeSet<String>,
    pub skipped: BTreeSet<String>,
    pub analysed: u64,
}

/// One binary with its rules of the shard, its copy of the tree and its work directory.
pub struct Side<'a> {
    pub label: &'a str,
    pub binary: &'a Path,
    pub rules: &'a BTreeSet<String>,
    pub tree: &'a Path,
    pub work: &'a Path,
}

/// Why a pass gave no result.
pub(super) enum Failure {
    /// The binary rejected its configuration.
    Refused(String),
    Broken(String),
}

impl Failure {
    pub(super) fn message(&self) -> &str {
        match self {
            Failure::Refused(message) | Failure::Broken(message) => message,
        }
    }
}

impl Side<'_> {
    /// One pass on its own, with what it reports.
    pub(super) fn try_pass(&self, pass: &Pass, number: usize) -> Result<Results, Failure> {
        let mut results = Results::default();
        self.check(pass, number, &mut results)?;
        Ok(results)
    }

    /// Runs every pass. A base binary that refuses the options of a rule (an option the change
    /// adds) is run without that rule, which is then named in `refused`.
    pub fn run(&self, plan: &[Pass], refused: &mut Vec<String>) -> Result<Results, String> {
        let mut results = Results::default();
        for (number, pass) in plan.iter().enumerate() {
            self.run_pass(pass, number, &mut results, refused)?;
        }
        Ok(results)
    }

    fn run_pass(
        &self,
        pass: &Pass,
        number: usize,
        results: &mut Results,
        refused: &mut Vec<String>,
    ) -> Result<(), String> {
        match self.check(pass, number, results) {
            Ok(()) => Ok(()),
            Err(Failure::Refused(message)) if self.label == "base" && !pass.optioned.is_empty() => {
                let rest = self.without_refused(pass, &message, refused)?;
                match rest {
                    Some(next) => self.run_pass(&next, number, results, refused),
                    None => Ok(()),
                }
            }
            Err(Failure::Refused(message) | Failure::Broken(message)) => {
                Err(format!("the {} binary cannot be compared: {message}", self.label))
            }
        }
    }

    /// The options pass without the rules the refusal names.
    fn without_refused(
        &self,
        pass: &Pass,
        message: &str,
        refused: &mut Vec<String>,
    ) -> Result<Option<Pass>, String> {
        let named = |id: &String| {
            let name = id.trim_start_matches("ward:").replace('/', ".");
            message.split(|c: char| !(c.is_alphanumeric() || "-._".contains(c))).any(|word| {
                word == name || word == format!("rules.{name}") || word.starts_with(&format!("rules.{name}."))
            })
        };
        let (out, kept): (Vec<&String>, Vec<&String>) = pass.optioned.iter().partition(|id| named(id));
        if out.is_empty() {
            return Err(format!("the base binary refuses the fixture options: {message}"));
        }
        refused.extend(out.iter().map(|id| (*id).clone()));
        if kept.is_empty() {
            return Ok(None);
        }
        let mut rules = Vec::new();
        for id in kept {
            let (shard, rule) = id.trim_start_matches("ward:").split_once('/').unwrap_or_default();
            let file = self.tree.join("testdata/rules").join(shard).join(rule).join("options.toml");
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            rules.push((id.clone(), text));
        }
        Ok(Some(passes::optioned(self.tree, &rules)))
    }

    fn check(&self, pass: &Pass, number: usize, results: &mut Results) -> Result<(), Failure> {
        let broken = |message: String| Failure::Broken(message);
        for (name, text) in &pass.files {
            fs::write(pass.directory.join(name), text).map_err(|e| broken(format!("{name}: {e}")))?;
        }
        let output = Command::new(self.binary)
            .args(["check", "--format", "json", "--severity", "info", "--max-findings", "0", "--verbose"])
            .current_dir(&pass.directory)
            // No cache is shared: not between the binaries, nor with an earlier run.
            .env("WARD_CACHE_DIR", self.work.join(format!("cache-{number}")))
            .output();
        for (name, _) in &pass.files {
            fs::remove_file(pass.directory.join(name)).map_err(|e| broken(format!("{name}: {e}")))?;
        }
        let output = output.map_err(|e| broken(format!("cannot start {}: {e}", self.binary.display())))?;
        let log = String::from_utf8_lossy(&output.stderr);
        let report: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
            let tail: Vec<&str> = log.lines().rev().take(LOG_TAIL).collect();
            broken(format!("{}: no report ({error}); {}", output.status, tail.join(" | ")))
        })?;
        match output.status.code() {
            Some(0 | 1) => {}
            Some(2) => return Err(Failure::Refused(report["error"].to_string())),
            _ => return Err(broken(format!("ended with {}", output.status))),
        }
        counted(pass, &log).map_err(broken)?;
        read(pass, &report, results)
    }
}

/// The rules each check says it runs must be the ones it was given.
fn counted(pass: &Pass, log: &str) -> Result<(), String> {
    let ran: Vec<usize> = log
        .lines()
        .filter_map(|line| line.split_once("event=ward-gate rules=")?.1.split(' ').next()?.parse().ok())
        .collect();
    if !pass.counts.is_empty() && ran != pass.counts {
        return Err(format!(
            "ran {ran:?} rules per check where {:?} were to run (pass {:?})",
            pass.counts.first(),
            pass.label
        ));
    }
    Ok(())
}

fn read(pass: &Pass, report: &Value, results: &mut Results) -> Result<(), Failure> {
    let checks = report["checks"].as_array().filter(|checks| !checks.is_empty());
    let checks = checks.ok_or_else(|| Failure::Refused(report["error"].to_string()))?;
    for check in checks {
        let status = check["status"].as_str().unwrap_or_default();
        let errors = check["stderr"].as_str().unwrap_or_default();
        if !["PASSED", "FAILED"].contains(&status) {
            let name = check["name"].as_str().unwrap_or_default();
            let summary = check["summary"].as_str().unwrap_or_default();
            let message = format!("check {name} is {status}: {summary} {errors}");
            // A configuration the gate rejects is reported by the check, not by the exit code.
            let refused = errors.contains("rules.") || errors.contains("ward-rules.toml");
            return Err(if refused { Failure::Refused(message) } else { Failure::Broken(message) });
        }
        if check["findingsTruncated"].as_bool().unwrap_or(false) {
            return Err(Failure::Broken("the findings are truncated".to_owned()));
        }
        results.errors.extend(errors.lines().map(|line| format!("{}{line}", pass.prefix)));
        for skipped in check["skippedFiles"].as_array().into_iter().flatten() {
            let file = skipped["file"].as_str().unwrap_or_default();
            let reason = skipped["reason"].as_str().unwrap_or_default();
            results.skipped.insert(format!("{}{file}: {reason}", pass.prefix));
        }
        results.analysed += check["files"]["analysed"].as_u64().unwrap_or(0);
        for finding in check["findings"].as_array().into_iter().flatten() {
            add(pass, finding, results);
        }
    }
    Ok(())
}

fn add(pass: &Pass, finding: &Value, results: &mut Results) {
    let text = |key: &str| finding[key].as_str().unwrap_or_default().to_owned();
    let found = Finding {
        file: format!("{}{}", pass.prefix, text("file")),
        line: finding["line"].as_u64().unwrap_or(0),
        column: finding["column"].as_u64().unwrap_or(0),
        certainty: text("certainty"),
        severity: text("severity"),
        label: pass.label.to_owned(),
    };
    *results.findings.entry(text("rule")).or_default().entry(found).or_insert(0) += 1;
}
