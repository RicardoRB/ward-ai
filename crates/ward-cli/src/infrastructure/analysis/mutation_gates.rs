//! The scored mutation gates (`stryker`, `mutation` for PIT, `mutmut`, `stryker-net`,
//! `cargo-mutants`): run the command of the check, then fail when the score in the report of its
//! tool is below the minimum. A report that cannot be read is an execution error, never a pass.

use crate::application::command_gate::CommandQualityGate;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::process::CommandExecutor;
use crate::domain::project::{BuildTool, Project};
use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;
use ward_native_gates::infrastructure::coverage::{modified, module_directories};

/// The check types this module runs.
pub const TYPES: [&str; 5] = ["stryker", "mutation", "mutmut", "stryker-net", "cargo-mutants"];

const SHOWN_SURVIVORS: usize = 5;
const STRYKER_REPORT: &str = "reports/mutation/mutation.json";
const STRYKER_NET_REPORT: &str = ".ward/stryker/reports/mutation-report.json";
const MUTMUT_RESULTS: &str = "mutants";
const CARGO_OUTCOMES: &str = "mutants.out/outcomes.json";
/// The mutants of the project that no test can tell from the original, one per line: `<name> -- <reason>`.
const EQUIVALENT_MUTANTS: &str = "mutants-equivalent.txt";
const REASON_SEPARATOR: &str = " -- ";
/// Killed, timed out and caught by type check: mutmut's detected statuses.
const MUTMUT_DETECTED: [i64; 8] = [1, 3, 24, 36, -24, 37, 152, 255];
/// Survived and no tests: mutmut's undetected statuses.
const MUTMUT_UNDETECTED: [i64; 3] = [0, 5, 33];
/// `cargo mutants` exits 2 when mutants were missed and 3 when some timed out: a finished run.
const CARGO_FINISHED: [i32; 2] = [2, 3];

/// The mutants of one report, or why it cannot be used.
struct Counts {
    detected: u64,
    undetected: u64,
    survivors: Vec<String>,
    /// The counts of each package (cargo-mutants only).
    packages: BTreeMap<String, Counts>,
    /// Lines of the equivalent-mutants file that are wrong (cargo-mutants only).
    problems: Vec<String>,
}

impl Counts {
    fn new(detected: u64, undetected: u64) -> Counts {
        Counts { detected, undetected, survivors: Vec::new(), packages: BTreeMap::new(), problems: Vec::new() }
    }

    fn valid(&self) -> u64 {
        self.detected + self.undetected
    }

    fn score(&self) -> u64 {
        if self.valid() == 0 { 0 } else { self.detected * 100 / self.valid() }
    }

    fn below(&self, minimum: u64) -> bool {
        self.detected * 100 < minimum * self.valid()
    }

    fn add(&mut self, other: Counts) {
        self.detected += other.detected;
        self.undetected += other.undetected;
        self.survivors.extend(other.survivors);
    }
}

pub struct MutationScoreGate {
    check: GateConfiguration,
    executor: Rc<dyn CommandExecutor>,
}

impl MutationScoreGate {
    pub fn new(check: GateConfiguration, executor: Rc<dyn CommandExecutor>) -> MutationScoreGate {
        MutationScoreGate { check, executor }
    }

    fn counts(&self, project: &Project, since: SystemTime) -> Result<Counts, String> {
        match self.check.gate_type.as_str() {
            "mutation" => pit(project, since),
            "mutmut" => mutmut(&project.root, since),
            "stryker" => stryker(&project.root, since),
            "stryker-net" => elements(&project.root, &project.root.join(STRYKER_NET_REPORT), since, "Stryker.NET's JSON report", STRYKER_NET_REPORT),
            _ => cargo_mutants(&project.root, since),
        }
    }

    fn hint(&self) -> &'static str {
        match self.check.gate_type.as_str() {
            "stryker" => "Enable Stryker's json reporter in the command, for example with `--reporters json`.",
            "mutmut" => "Run `mutmut run` from mutmut 3, which writes its results under mutants/.",
            "stryker-net" => "Run `dotnet stryker --reporter json --output .ward/stryker`, which writes the JSON report Ward reads.",
            "cargo-mutants" => "Run `cargo mutants`, which writes its results under mutants.out/ (outcomes.json).",
            _ => "Run PIT with its XML output format, which writes mutations.xml.",
        }
    }

    fn command(&self, project: &Project) -> GateResult {
        let result = CommandQualityGate::new(&self.check.name, Rc::clone(&self.executor), self.check.command.clone()).defaulting_to(&self.check.gate_type).execute(project);
        let finished = self.check.gate_type == "cargo-mutants" && CARGO_FINISHED.contains(&result.exit_code);
        if result.status == GateStatus::Failed && finished {
            return GateResult { status: GateStatus::Passed, ..result };
        }
        result
    }
}

impl QualityGate for MutationScoreGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        // File systems may store modification times at second precision.
        let start = SystemTime::now() - std::time::Duration::from_secs(1);
        let result = self.command(project);
        if result.status != GateStatus::Passed {
            return result;
        }
        let minimum = u64::try_from(self.check.minimum.unwrap_or(0)).unwrap_or(0);
        let hint = self.hint();
        let (status, summary) = match self.counts(project, start) {
            Err(problem) => {
                log::info!("event=mutation-report-unusable gate={} reason=unreadable", self.check.name);
                (GateStatus::ExecutionError, format!("{problem} {hint}"))
            }
            Ok(counts) if counts.valid() == 0 => {
                log::info!("event=mutation-report-unusable gate={} reason=no-valid-mutants", self.check.name);
                (GateStatus::ExecutionError, format!("The mutation report has no valid mutants, so no mutation score can be computed. {hint}"))
            }
            Ok(counts) => self.verdict(&counts, minimum),
        };
        GateResult { status, summary: Some(summary), ..result }
    }
}

impl MutationScoreGate {
    fn verdict(&self, counts: &Counts, minimum: u64) -> (GateStatus, String) {
        log::info!("event=mutation-score gate={} detected={} undetected={} score={} minimum={minimum}", self.check.name, counts.detected, counts.undetected, counts.score());
        let packages = self.packages_below(counts);
        let mut failures = Vec::new();
        if counts.below(minimum) {
            failures.push(format!("Mutation score {}% is below the minimum of {minimum}%.{}", counts.score(), survivors(counts)));
        }
        if !packages.is_empty() {
            failures.push(format!("Packages below their minimum: {}.", packages.join(", ")));
        }
        if !counts.problems.is_empty() {
            failures.push(format!("{EQUIVALENT_MUTANTS}: {}.", counts.problems.join("; ")));
        }
        if failures.is_empty() {
            return (GateStatus::Passed, format!("Mutation score {}% meets the minimum of {minimum}%.", counts.score()));
        }
        (GateStatus::Failed, failures.join(" "))
    }

    /// The packages that have their own minimum and score below it; a package the run did not mutate has no score to compare.
    fn packages_below(&self, counts: &Counts) -> Vec<String> {
        let mut below = Vec::new();
        for (package, minimum) in &self.check.package_minimums {
            let minimum = u64::try_from(*minimum).unwrap_or(0);
            match counts.packages.get(package) {
                Some(own) if own.below(minimum) => below.push(format!("{package} {}% (minimum {minimum}%)", own.score())),
                Some(_) => {}
                None => log::debug!("event=package-not-mutated gate={} package={package}", self.check.name),
            }
        }
        below
    }
}

/// Names the first undetected mutants, so the user knows where to add an assertion.
fn survivors(counts: &Counts) -> String {
    if counts.survivors.is_empty() {
        return String::new();
    }
    let shown: Vec<&str> = counts.survivors.iter().take(SHOWN_SURVIVORS).map(String::as_str).collect();
    let more = counts.survivors.len() - shown.len();
    let tail = if more > 0 { format!(" and {more} more.") } else { ".".to_owned() };
    format!(" Surviving mutants: {}{tail}", shown.join(", "))
}

/// The files of `candidates` that exist and were written at or after `since`, or why there are none.
fn fresh(candidates: Vec<PathBuf>, since: SystemTime, what: &str, relative: &str) -> Result<Vec<PathBuf>, String> {
    let present: Vec<PathBuf> = candidates.into_iter().filter(|file| file.is_file()).collect();
    if present.is_empty() {
        return Err(format!("{what} {relative} is missing."));
    }
    let fresh: Vec<PathBuf> = present.into_iter().filter(|file| modified(file) >= since).collect();
    if fresh.is_empty() {
        return Err(format!("{what} {relative} was written before the gate started."));
    }
    Ok(fresh)
}

fn pit_path(tool: BuildTool) -> &'static str {
    if tool == BuildTool::Gradle { "build/reports/pitest/mutations.xml" } else { "target/pit-reports/mutations.xml" }
}

/// PIT's `mutations.xml`; a Gradle build sums the fresh reports of the root and of every module.
fn pit(project: &Project, since: SystemTime) -> Result<Counts, String> {
    let relative = pit_path(project.build_tool);
    let candidates = if project.build_tool == BuildTool::Gradle {
        module_directories(&project.root).into_iter().map(|dir| dir.join(relative)).collect()
    } else {
        vec![project.root.join(relative)]
    };
    let mutation = Regex::new(r#"<mutation\s[^>]*?\bdetected=['"](true|false)['"]"#).map_err(|e| e.to_string())?;
    let mut total = Counts::new(0, 0);
    for report in fresh(candidates, since, "PIT's XML report", relative)? {
        let text = fs::read_to_string(&report).map_err(|_| format!("PIT's XML report {relative} cannot be parsed."))?;
        for found in mutation.captures_iter(&text) {
            if &found[1] == "true" { total.detected += 1 } else { total.undetected += 1 }
        }
    }
    Ok(total)
}

/// mutmut 3's per-file `.meta` results under `mutants/`.
fn mutmut(root: &Path, since: SystemTime) -> Result<Counts, String> {
    let mut files = Vec::new();
    meta_files(&root.join(MUTMUT_RESULTS), &mut files);
    files.sort();
    let what = format!("mutmut's results under {MUTMUT_RESULTS}/");
    if files.is_empty() {
        return Err(format!("{what} are missing."));
    }
    if !files.iter().any(|file| modified(file) >= since) {
        return Err(format!("{what} were written before the gate started."));
    }
    let mut total = Counts::new(0, 0);
    for file in &files {
        let unreadable = || format!("mutmut's result file {MUTMUT_RESULTS}/{} cannot be parsed.", file.strip_prefix(root.join(MUTMUT_RESULTS)).unwrap_or(file).display());
        let json: Value = serde_json::from_str(&fs::read_to_string(file).map_err(|_| unreadable())?).map_err(|_| unreadable())?;
        let codes: Vec<i64> = json.get("exit_code_by_key").and_then(Value::as_object).map(|map| map.values().filter_map(Value::as_i64).collect()).unwrap_or_default();
        total.detected += codes.iter().filter(|code| MUTMUT_DETECTED.contains(code)).count() as u64;
        total.undetected += codes.iter().filter(|code| MUTMUT_UNDETECTED.contains(code)).count() as u64;
    }
    Ok(total)
}

fn meta_files(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            meta_files(&path, found);
        } else if path.to_string_lossy().ends_with(".meta") {
            found.push(path);
        }
    }
}

/// Stryker's JSON report of the project, or of every workspace member below it.
fn stryker(root: &Path, since: SystemTime) -> Result<Counts, String> {
    let candidates = module_directories(root).into_iter().map(|dir| dir.join(STRYKER_REPORT)).collect();
    let mut total = Counts::new(0, 0);
    for report in fresh(candidates, since, "Stryker's JSON report", STRYKER_REPORT)? {
        total.add(elements_of(root, &report, "Stryker's JSON report", STRYKER_REPORT)?);
    }
    Ok(total)
}

fn elements(root: &Path, report: &Path, since: SystemTime, what: &str, relative: &str) -> Result<Counts, String> {
    let fresh = fresh(vec![report.to_path_buf()], since, what, relative)?;
    elements_of(root, &fresh[0], what, relative)
}

/// A report in the mutation-testing-elements JSON format.
fn elements_of(root: &Path, report: &Path, what: &str, relative: &str) -> Result<Counts, String> {
    let unparsable = || format!("{what} {relative} cannot be parsed.");
    let json: Value = serde_json::from_str(&fs::read_to_string(report).map_err(|_| unparsable())?).map_err(|_| unparsable())?;
    let base = format!("{}/", root.display());
    let mut counts = Counts::new(0, 0);
    let files = json.get("files").and_then(Value::as_object).into_iter().flatten();
    for (name, file) in files {
        for mutant in file.get("mutants").and_then(Value::as_array).into_iter().flatten() {
            match mutant.get("status").and_then(Value::as_str) {
                Some("Killed" | "Timeout") => counts.detected += 1,
                Some("Survived" | "NoCoverage") => {
                    counts.undetected += 1;
                    let line = mutant.pointer("/location/start/line").and_then(Value::as_u64).unwrap_or(0);
                    let mutator = mutant.get("mutatorName").and_then(Value::as_str).unwrap_or("mutant");
                    counts.survivors.push(format!("{}:{line} {mutator}", name.strip_prefix(&base).unwrap_or(name)));
                }
                _ => {}
            }
        }
    }
    Ok(counts)
}

/// `mutants.out/outcomes.json`: each mutant's package, name and summary. A missed mutant that
/// `mutants-equivalent.txt` lists counts as caught.
fn cargo_mutants(root: &Path, since: SystemTime) -> Result<Counts, String> {
    let report = fresh(vec![root.join(CARGO_OUTCOMES)], since, "cargo-mutants' report", CARGO_OUTCOMES)?;
    let unparsable = || format!("cargo-mutants' report {CARGO_OUTCOMES} cannot be parsed.");
    let json: Value = serde_json::from_str(&fs::read_to_string(&report[0]).map_err(|_| unparsable())?).map_err(|_| unparsable())?;
    let outcomes = json.get("outcomes").and_then(Value::as_array).ok_or_else(unparsable)?;
    let (equivalent, mut problems) = equivalent_mutants(root);
    let mut seen = HashSet::new();
    let mut counts = Counts::new(0, 0);
    for outcome in outcomes {
        let Some(mutant) = outcome.pointer("/scenario/Mutant") else { continue };
        let name = mutant.get("name").and_then(Value::as_str).unwrap_or_default();
        let package = mutant.get("package").and_then(Value::as_str).unwrap_or_default();
        seen.insert(name);
        let own = counts.packages.entry(package.to_owned()).or_insert_with(|| Counts::new(0, 0));
        match outcome.get("summary").and_then(Value::as_str) {
            Some("CaughtMutant" | "Timeout") => own.detected += 1,
            Some("MissedMutant") if equivalent.contains_key(name) => {
                log::debug!("event=equivalent-mutant gate=cargo-mutants mutant={name}");
                own.detected += 1;
            }
            Some("MissedMutant") => {
                own.undetected += 1;
                counts.survivors.push(name.to_owned());
            }
            _ => {}
        }
    }
    for (name, line) in &equivalent {
        if !seen.contains(name.as_str()) {
            problems.push(format!("line {line} names a mutant the run does not have ({name})"));
        }
    }
    counts.detected = counts.packages.values().map(|own| own.detected).sum();
    counts.undetected = counts.packages.values().map(|own| own.undetected).sum();
    counts.problems = problems;
    Ok(counts)
}

/// The mutant names of `mutants-equivalent.txt` with their line numbers, and the lines without a reason.
fn equivalent_mutants(root: &Path) -> (BTreeMap<String, usize>, Vec<String>) {
    let mut names = BTreeMap::new();
    let mut problems = Vec::new();
    let Ok(text) = fs::read_to_string(root.join(EQUIVALENT_MUTANTS)) else { return (names, problems) };
    for (index, line) in text.lines().enumerate().map(|(index, line)| (index + 1, line.trim())) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match line.split_once(REASON_SEPARATOR).map(|(name, reason)| (name.trim(), reason.trim())) {
            Some((name, reason)) if !name.is_empty() && !reason.is_empty() => {
                names.insert(name.to_owned(), index);
            }
            _ => problems.push(format!("line {index} has no reason after '{}'", REASON_SEPARATOR.trim())),
        }
    }
    (names, problems)
}

#[cfg(test)]
mod tests {
    use crate::domain::partial::Focus;
    use super::*;
    use crate::domain::process::CommandResult;
    use crate::domain::project::{Framework, Language};
    use std::time::Duration;

    struct Exits(i32);

    impl CommandExecutor for Exits {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::finished(self.0, "", "", Duration::ZERO)
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-mutation-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    fn gate(gate_type: &str, minimum: i64, exit: i32) -> MutationScoreGate {
        MutationScoreGate::new(GateConfiguration { gate_type: gate_type.to_owned(), minimum: Some(minimum), ..GateConfiguration::simple(gate_type, true, &["tool"]) }, Rc::new(Exits(exit)))
    }

    fn project(root: &Path, tool: BuildTool) -> Project {
        Project::new(root.to_path_buf(), Language::Java, tool, Framework::None)
    }

    #[test]
    fn a_pit_report_is_scored_against_the_minimum() {
        let root = scratch("pit");
        fs::create_dir_all(root.join("target/pit-reports")).expect("dir");
        let xml = "<mutations><mutation detected='true' status='KILLED'/><mutation detected='true'/><mutation detected='false'/></mutations>";
        fs::write(root.join("target/pit-reports/mutations.xml"), xml).expect("report");
        let met = gate("mutation", 66, 0).execute(&project(&root, BuildTool::Maven));
        assert_eq!((met.status, met.summary.as_deref()), (GateStatus::Passed, Some("Mutation score 66% meets the minimum of 66%.")));
        let low = gate("mutation", 67, 0).execute(&project(&root, BuildTool::Maven));
        assert_eq!(low.status, GateStatus::Failed);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn mutmut_results_count_by_exit_code_and_a_missing_report_is_an_execution_error() {
        let root = scratch("mutmut");
        let missing = gate("mutmut", 50, 0).execute(&project(&root, BuildTool::Uv));
        assert_eq!(missing.status, GateStatus::ExecutionError);
        fs::create_dir_all(root.join("mutants/pkg")).expect("dir");
        fs::write(root.join("mutants/pkg/a.py.meta"), r#"{"exit_code_by_key":{"a":1,"b":0,"c":null,"d":33,"e":3}}"#).expect("meta");
        let result = gate("mutmut", 50, 0).execute(&project(&root, BuildTool::Uv));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Passed, Some("Mutation score 50% meets the minimum of 50%.")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    struct Scored;

    impl crate::application::gates::NativeGates for Scored {
        fn create(&self, check: &GateConfiguration, _: &Focus) -> Box<dyn QualityGate> {
            Box::new(MutationScoreGate::new(check.clone(), Rc::new(Exits(0))))
        }
    }

    #[test]
    fn a_stryker_check_with_a_directory_reads_the_report_of_that_folder() {
        let root = scratch("stryker-dir");
        let package = root.join("apps").join("web");
        fs::create_dir_all(package.join("reports").join("mutation")).expect("dir");
        let json = r#"{"files":{"src/a.ts":{"mutants":[{"status":"Killed"},{"status":"Killed"}]}}}"#;
        fs::write(package.join("reports").join("mutation").join("mutation.json"), json).expect("report");
        let check = GateConfiguration { gate_type: "stryker".to_owned(), minimum: Some(80), command: Vec::new(), directory: Some("apps/web".to_owned()), ..GateConfiguration::simple("mutation", true, &[]) };
        let factory = crate::application::gates::GateFactory::new(Rc::new(Exits(0)), Box::new(Scored));
        let configuration = crate::domain::config::WardConfiguration { checks: vec![check], max_findings: 50, cache: Default::default() };
        let result = factory.create(&configuration, &[])[0].execute(&project(&root, BuildTool::Npm));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Passed, Some("Mutation score 100% meets the minimum of 80%.")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn stryker_survivors_are_named_and_cargo_mutants_exit_two_is_a_finished_run() {
        let root = scratch("stryker");
        fs::create_dir_all(root.join("reports/mutation")).expect("dir");
        let json = r#"{"files":{"src/a.ts":{"mutants":[{"status":"Killed"},{"status":"Survived","mutatorName":"Plus","location":{"start":{"line":3}}},{"status":"Ignored"}]}}}"#;
        fs::write(root.join("reports/mutation/mutation.json"), json).expect("report");
        let result = gate("stryker", 80, 0).execute(&project(&root, BuildTool::Npm));
        assert_eq!(result.status, GateStatus::Failed);
        assert_eq!(result.summary.as_deref(), Some("Mutation score 50% is below the minimum of 80%. Surviving mutants: src/a.ts:3 Plus."));
        outcomes(&root, &[("p", "a", "CaughtMutant"), ("p", "b", "CaughtMutant"), ("p", "c", "MissedMutant")]);
        let cargo = gate("cargo-mutants", 60, 2).execute(&project(&root, BuildTool::Cargo));
        assert_eq!(cargo.status, GateStatus::Passed);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    fn outcomes(root: &Path, mutants: &[(&str, &str, &str)]) {
        fs::create_dir_all(root.join("mutants.out")).expect("dir");
        let items: Vec<String> = mutants.iter().map(|(package, name, summary)| format!(r#"{{"scenario":{{"Mutant":{{"name":"{name}","package":"{package}"}}}},"summary":"{summary}"}}"#)).collect();
        let json = format!(r#"{{"outcomes":[{{"scenario":"Baseline","summary":"Success"}},{}]}}"#, items.join(","));
        fs::write(root.join("mutants.out/outcomes.json"), json).expect("outcomes");
    }

    fn per_package(minimums: &[(&str, i64)], exit: i32) -> MutationScoreGate {
        let mut check = GateConfiguration { gate_type: "cargo-mutants".to_owned(), minimum: Some(60), ..GateConfiguration::simple("cargo-mutants", true, &["tool"]) };
        check.package_minimums = minimums.iter().map(|(package, score)| ((*package).to_owned(), *score)).collect();
        MutationScoreGate::new(check, Rc::new(Exits(exit)))
    }

    /// Package `a` has 9 of 10 caught and package `b` 1 of 2: the total, 10 of 12, is 83%.
    fn two_packages(root: &Path) {
        let mut mutants = Vec::new();
        for n in 0..9 {
            mutants.push(("a", format!("a.rs:{n}: caught"), "CaughtMutant"));
        }
        mutants.push(("a", "a.rs:9: missed".to_owned(), "MissedMutant"));
        mutants.push(("b", "b.rs:1: caught".to_owned(), "Timeout"));
        mutants.push(("b", "b.rs:2: missed".to_owned(), "MissedMutant"));
        mutants.push(("b", "b.rs:3: unviable".to_owned(), "Unviable"));
        let borrowed: Vec<(&str, &str, &str)> = mutants.iter().map(|(package, name, summary)| (*package, name.as_str(), *summary)).collect();
        outcomes(root, &borrowed);
    }

    #[test]
    fn a_package_under_its_own_minimum_fails_while_the_total_passes() {
        let root = scratch("package-fails");
        two_packages(&root);
        let result = per_package(&[("b", 75)], 2).execute(&project(&root, BuildTool::Cargo));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Failed, Some("Packages below their minimum: b 50% (minimum 75%).")));
        let met = per_package(&[("a", 75)], 2).execute(&project(&root, BuildTool::Cargo));
        assert_eq!((met.status, met.summary.as_deref()), (GateStatus::Passed, Some("Mutation score 83% meets the minimum of 60%.")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn a_package_without_its_own_minimum_counts_only_in_the_total_against_the_default() {
        let root = scratch("package-default");
        two_packages(&root);
        let result = per_package(&[], 2).execute(&project(&root, BuildTool::Cargo));
        assert_eq!(result.status, GateStatus::Passed);
        let strict = MutationScoreGate::new(GateConfiguration { minimum: Some(84), ..per_package(&[], 2).check }, Rc::new(Exits(2))).execute(&project(&root, BuildTool::Cargo));
        assert_eq!((strict.status, strict.summary.as_deref()), (GateStatus::Failed, Some("Mutation score 83% is below the minimum of 84%. Surviving mutants: a.rs:9: missed, b.rs:2: missed.")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn an_equivalent_mutant_that_survives_counts_as_caught() {
        let root = scratch("equivalent");
        two_packages(&root);
        fs::write(root.join("mutants-equivalent.txt"), "# why each one cannot be told apart\nb.rs:2: missed -- the replaced value is never read\n").expect("list");
        let result = per_package(&[("b", 100)], 2).execute(&project(&root, BuildTool::Cargo));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Passed, Some("Mutation score 91% meets the minimum of 60%.")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn a_stale_or_reasonless_equivalent_line_is_reported() {
        let root = scratch("stale");
        two_packages(&root);
        fs::write(root.join("mutants-equivalent.txt"), "b.rs:2: missed\ngone.rs:1: replace x with y -- it was removed\n").expect("list");
        let result = per_package(&[], 2).execute(&project(&root, BuildTool::Cargo));
        let expected = "mutants-equivalent.txt: line 1 has no reason after '--'; line 2 names a mutant the run does not have (gone.rs:1: replace x with y).";
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Failed, Some(expected)));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }
}
