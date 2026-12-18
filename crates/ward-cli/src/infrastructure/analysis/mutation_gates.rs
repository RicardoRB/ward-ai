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
const CARGO_RESULTS: &str = "mutants.out";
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
}

impl Counts {
    fn new(detected: u64, undetected: u64) -> Counts {
        Counts { detected, undetected, survivors: Vec::new() }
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
            "cargo-mutants" => "Run `cargo mutants`, which writes its results under mutants.out/.",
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
            Ok(counts) => {
                log::info!("event=mutation-score gate={} detected={} undetected={} score={} minimum={minimum}", self.check.name, counts.detected, counts.undetected, counts.score());
                if counts.below(minimum) {
                    (GateStatus::Failed, format!("Mutation score {}% is below the minimum of {minimum}%.{}", counts.score(), survivors(&counts)))
                } else {
                    (GateStatus::Passed, format!("Mutation score {}% meets the minimum of {minimum}%.", counts.score()))
                }
            }
        };
        GateResult { status, summary: Some(summary), ..result }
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

/// `caught.txt` and `timeout.txt` hold the detected mutants and `missed.txt` the survivors.
fn cargo_mutants(root: &Path, since: SystemTime) -> Result<Counts, String> {
    let directory = root.join(CARGO_RESULTS);
    let what = format!("cargo-mutants' results under {CARGO_RESULTS}/");
    let caught = directory.join("caught.txt");
    if !caught.is_file() {
        return Err(format!("{what} are missing."));
    }
    if modified(&caught) < since {
        return Err(format!("{what} were written before the gate started."));
    }
    let lines = |name: &str| -> Result<Vec<String>, String> {
        let file = directory.join(name);
        if !file.is_file() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&file).map_err(|_| format!("{what} cannot be read."))?;
        Ok(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned).collect())
    };
    let missed = lines("missed.txt")?;
    let detected = lines("caught.txt")?.len() + lines("timeout.txt")?.len();
    Ok(Counts { detected: detected as u64, undetected: missed.len() as u64, survivors: missed })
}

#[cfg(test)]
mod tests {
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
        let _ = fs::remove_dir_all(&dir);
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
        let _ = fs::remove_dir_all(root);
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
        let _ = fs::remove_dir_all(root);
    }

    struct Scored;

    impl crate::application::gates::NativeGates for Scored {
        fn create(&self, check: &GateConfiguration, _: &[String]) -> Box<dyn QualityGate> {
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
        let _ = fs::remove_dir_all(root);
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
        fs::create_dir_all(root.join("mutants.out")).expect("dir");
        fs::write(root.join("mutants.out/caught.txt"), "a\nb\n").expect("caught");
        fs::write(root.join("mutants.out/missed.txt"), "c\n").expect("missed");
        let cargo = gate("cargo-mutants", 60, 2).execute(&project(&root, BuildTool::Cargo));
        assert_eq!(cargo.status, GateStatus::Passed);
        let _ = fs::remove_dir_all(root);
    }
}
