//! The run of every implemented rule of a language on its fixtures, with the summary of what ran.
//! A fixture test includes this file with `#[path]` at the root of its crate, as
//! `rule_fixtures_sweep`, and implements `Sweep`. `WARD_FIXTURES_CHECK=a,b` limits the run to the
//! rules of those checks.

use crate::rule_fixtures_case::{CaseRunner, run_case};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use toml::Value;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

/// The rules of a language and what the run does with each.
pub trait Sweep: CaseRunner {
    fn rules(&self) -> Vec<RuleDefinition>;

    fn directory_of(&self, rule: &RuleDefinition) -> PathBuf;

    /// The checks the providers of the language register and the run can run.
    fn known(&self) -> &[String];

    /// Whether the run takes the rule whose fixtures are in `directory`.
    fn takes(&self, _directory: &Path) -> bool {
        true
    }

    /// Whether a rule of another matcher (no check in its body) runs, else it is left out.
    fn runs_other_matchers(&self) -> bool {
        true
    }

    /// Whether a rule whose check is not registered fails, else it is counted as pending.
    fn fails_unregistered_checks(&self) -> bool {
        false
    }
}

/// The check a rule body names; empty for a rule of another matcher.
pub fn check_of(rule: &RuleDefinition) -> String {
    // A one-line body (`measure=lines; ...`) belongs to the measure matcher, not to a check.
    let Ok(body) = rule.body().parse::<toml::Table>() else {
        return String::new();
    };
    body.get("check").and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The checks `WARD_FIXTURES_CHECK` limits the run to; none means every check.
fn checks_limited_to() -> Vec<String> {
    std::env::var("WARD_FIXTURES_CHECK").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default()
}

/// What a run counted: the rules that passed and ran under each name, those that wait and those left out.
#[derive(Default)]
struct Summary {
    tally: BTreeMap<String, (usize, usize)>,
    pending_by: BTreeMap<String, usize>,
    failures: Vec<String>,
    pending: usize,
    awaiting: usize,
    other: usize,
}

impl Summary {
    fn record_pending(&mut self, rule: &RuleDefinition, check: String) {
        self.pending += 1;
        if std::env::var("WARD_SHOW").is_ok_and(|w| w == check) {
            eprintln!("SHOW {}\n{}", rule.id(), rule.body());
        }
        *self.pending_by.entry(check).or_default() += 1;
    }

    fn record_run(&mut self, rule: &RuleDefinition, name: String, outcome: Option<String>) {
        let entry = self.tally.entry(name).or_default();
        entry.1 += 1;
        match outcome {
            None => entry.0 += 1,
            Some(why) if why == "not run" && rule.capability() != RuleCapability::Syntax => {
                entry.1 -= 1;
                self.awaiting += 1;
            }
            Some(why) => self.failures.push(format!("{}: {why}", rule.id())),
        }
    }

    fn add(&mut self, other: Self) {
        for (name, (passed, total)) in other.tally {
            let entry = self.tally.entry(name).or_default();
            entry.0 += passed;
            entry.1 += total;
        }
        for (check, count) in other.pending_by {
            *self.pending_by.entry(check).or_default() += count;
        }
        self.failures.extend(other.failures);
        self.pending += other.pending;
        self.awaiting += other.awaiting;
        self.other += other.other;
    }

    fn print(&self) {
        for (check, (passed, total)) in &self.tally {
            eprintln!("fixtures {check}: {passed}/{total}");
        }
        for (check, count) in &self.pending_by {
            eprintln!("pending {check}: {count}");
        }
        eprintln!(
            "fixtures pending (check not ported): {}; awaiting a view: {}; other matchers: {}",
            self.pending, self.awaiting, self.other
        );
    }
}

/// Runs the rule on every case of its fixtures.
fn run_rule(runner: &impl Sweep, summary: &mut Summary, rule: &RuleDefinition, directory: &Path, name: String) {
    let outcome = runner.cases(directory).iter().find_map(|case| run_case(runner, rule, directory, case));
    summary.record_run(rule, name, outcome);
}

/// Runs the rule as its check says: a rule of another matcher, a registered check or one that is not.
fn visit(runner: &impl Sweep, summary: &mut Summary, rule: &RuleDefinition, directory: &Path) {
    let check = check_of(rule);
    if check.is_empty() {
        summary.other += 1;
        if runner.runs_other_matchers() {
            run_rule(runner, summary, rule, directory, "structural".to_owned());
        }
    } else if check == "forbidden-node" || runner.known().contains(&check) {
        run_rule(runner, summary, rule, directory, check);
    } else if runner.fails_unregistered_checks() {
        summary.failures.push(format!("{}: no provider registers the check {check}", rule.id()));
    } else {
        summary.record_pending(rule, check);
    }
}

/// Runs every implemented rule on its fixtures and returns what differed, one line for each rule. The rules are
/// shared out among the cores: each thread takes the next rule that none has taken.
pub fn sweep(runner: &(impl Sweep + Sync)) -> Vec<String> {
    let only = checks_limited_to();
    let rules = runner.rules();
    let next = AtomicUsize::new(0);
    let run = || {
        let mut summary = Summary::default();
        while let Some(rule) = rules.get(next.fetch_add(1, Ordering::Relaxed)) {
            let directory = runner.directory_of(rule);
            if directory.is_dir() && runner.takes(&directory) && (only.is_empty() || only.contains(&check_of(rule))) {
                visit(runner, &mut summary, rule, &directory);
            }
        }
        summary
    };
    let mut summary = Summary::default();
    thread::scope(|scope| {
        let threads: Vec<_> = (0..thread::available_parallelism().map_or(1, usize::from)).map(|_| scope.spawn(run)).collect();
        for thread in threads {
            summary.add(thread.join().expect("a thread that runs fixtures"));
        }
    });
    summary.failures.sort();
    summary.print();
    summary.failures
}

/// Fails when the run of the fixtures found a difference.
pub fn assert_no_failures(failures: &[String]) {
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}
