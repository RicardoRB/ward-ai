use super::*;
use crate::domain::coverage::{Entry, FileLines, Function, Kind, LineHits};
use crate::domain::gate::Status;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

struct FakeFiles {
    reports: BTreeMap<String, Result<LineHits, String>>,
    ages: BTreeMap<String, u64>,
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

impl CoverageFiles for FakeFiles {
    fn module_directories(&self, root: &Path) -> Vec<PathBuf> {
        vec![root.to_path_buf()]
    }
    fn matching(&self, root: &Path, glob: &str) -> Vec<PathBuf> {
        let prefix = glob.trim_end_matches('*');
        self.reports.keys().filter(|name| name.starts_with(prefix)).map(|name| root.join(name)).collect()
    }
    fn is_file(&self, file: &Path) -> bool {
        self.reports.keys().any(|name| file.ends_with(name))
    }
    fn modified(&self, file: &Path) -> SystemTime {
        let name = file.strip_prefix("/p").unwrap_or(file).to_string_lossy().trim_start_matches('/').to_owned();
        at(self.ages.get(&name).copied().unwrap_or(0))
    }
    fn read(&self, path: &Path) -> Result<LineHits, String> {
        let name = path.strip_prefix("/p").unwrap_or(path).to_string_lossy().trim_start_matches('/').to_owned();
        self.reports.get(&name).cloned().unwrap_or_else(|| Err("missing".to_owned()))
    }
}

struct Listing(Vec<SourceFile>);

impl SourceListing for Listing {
    fn sources(&self, _: &Path) -> Vec<SourceFile> {
        self.0.clone()
    }
}

struct Measures(Result<Option<Vec<Function>>, String>);

impl FunctionMeasures for Measures {
    fn functions(&self, _: &SourceFile) -> Result<Option<Vec<Function>>, String> {
        self.0.clone()
    }
}

fn lines(coverable: &[u32], covered: &[u32], branches: &[(u32, u32)]) -> FileLines {
    let taken = branches.iter().map(|(line, _)| (*line, 1)).collect();
    FileLines::new(coverable.iter().copied().collect(), covered.iter().copied().collect(), branches.iter().copied().collect(), taken)
}

fn report(name: &str, entries: Vec<(&str, FileLines)>, branches: bool) -> (String, Result<LineHits, String>) {
    let entries = entries.into_iter().map(|(file, lines)| Entry { kind: Kind::Path, name: file.to_owned(), lines }).collect();
    (name.to_owned(), Ok(LineHits { report: PathBuf::from(format!("/p/{name}")), entries, records_branches: branches }))
}

fn files(reports: Vec<(String, Result<LineHits, String>)>, ages: &[(&str, u64)]) -> FakeFiles {
    FakeFiles { reports: reports.into_iter().collect(), ages: ages.iter().map(|(name, age)| ((*name).to_owned(), *age)).collect() }
}

fn source(path: &str) -> SourceFile {
    SourceFile { path: path.to_owned(), text: String::new() }
}

fn settings(minimum: u64) -> CoverageSettings {
    CoverageSettings { minimum, minimum_branches: None, reports: vec!["cov.lcov".to_owned()], conventional: Err("Pip".to_owned()) }
}

fn run(files: &FakeFiles, settings: CoverageSettings, started: Option<SystemTime>) -> crate::domain::gate::GateOutcome {
    let listing = Listing(vec![source("src/a.py")]);
    CoverageGate { name: "coverage".to_owned(), settings, files, sources: &listing }.execute(Path::new("/p"), started)
}

#[test]
fn coverage_meets_or_falls_below_the_minimum_and_says_so() {
    let fake = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[1, 2, 3, 4], &[1, 2, 3], &[]))], false)], &[("cov.lcov", 10), ("src/a.py", 5)]);
    let passed = run(&fake, settings(75), None);
    assert_eq!((passed.status, passed.summary.as_str()), (Status::Passed, "Line coverage 75% meets the minimum of 75%."));
    let failed = run(&fake, settings(76), None);
    assert_eq!((failed.status, failed.summary.as_str()), (Status::Failed, "Line coverage 75% is below the minimum of 76%."));
}

#[test]
fn branch_minimums_need_branch_records_and_are_reported_beside_the_lines() {
    let with = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[1], &[1], &[(1, 2)]))], true)], &[("cov.lcov", 10)]);
    let both = CoverageSettings { minimum_branches: Some(50), ..settings(50) };
    let outcome = run(&with, both, None);
    assert_eq!(outcome.summary, "Line coverage 100% meets the minimum of 50%. Branch coverage 50% meets the minimum of 50%.");
    let without = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[1], &[1], &[]))], false)], &[("cov.lcov", 10)]);
    let refused = run(&without, CoverageSettings { minimum_branches: Some(50), ..settings(50) }, None);
    assert_eq!(refused.status, Status::ExecutionError);
    assert!(refused.summary.starts_with("The coverage reports record no branches"));
}

#[test]
fn unusable_reports_are_execution_errors_not_passes() {
    let stale = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[1], &[1], &[]))], false)], &[("cov.lcov", 1), ("src/a.py", 9)]);
    assert!(run(&stale, settings(1), None).summary.starts_with("cov.lcov is older than src/a.py, which it names."));
    let old = run(&stale, settings(1), Some(at(5)));
    assert!(old.summary.starts_with("No coverage report was written after the command started"));
    let empty = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[], &[], &[]))], false)], &[("cov.lcov", 10)]);
    assert!(run(&empty, settings(1), None).summary.starts_with("The coverage reports have no coverable line."));
    let broken = files(vec![("cov.lcov".to_owned(), Err("x".to_owned()))], &[]);
    assert!(run(&broken, settings(1), None).summary.starts_with("cov.lcov cannot be parsed as a JaCoCo XML or lcov report"));
    let none = files(Vec::new(), &[]);
    assert_eq!(run(&none, settings(1), None).summary, "The coverage report cov.lcov does not exist. Run the test gate first, so that the tests write the report.");
}

#[test]
fn a_report_is_found_by_glob_or_by_the_conventional_path() {
    let fake = files(vec![report("out/a.lcov", vec![("src/a.py", lines(&[1], &[1], &[]))], false)], &[("out/a.lcov", 10)]);
    let globbed = CoverageSettings { reports: vec!["out/*".to_owned()], ..settings(1) };
    assert_eq!(run(&fake, globbed, Some(at(0))).status, Status::Passed);
    let nothing = CoverageSettings { reports: vec!["zzz/*".to_owned()], ..settings(1) };
    assert!(run(&fake, nothing, None).summary.starts_with("No coverage report matches zzz/*."));
    let conventional = CoverageSettings { reports: Vec::new(), conventional: Ok("out/a.lcov".to_owned()), ..settings(1) };
    assert_eq!(run(&fake, conventional, Some(at(0))).status, Status::Passed);
    let missing = CoverageSettings { reports: Vec::new(), conventional: Ok("nope".to_owned()), ..settings(1) };
    assert!(run(&fake, missing, None).summary.starts_with("No coverage report nope was found."));
    let unknown = CoverageSettings { reports: Vec::new(), ..settings(1) };
    assert_eq!(run(&fake, unknown, None).summary, "Pip has no conventional coverage report location; set 'report'.");
}

fn crap(files: &FakeFiles, measures: &Measures, max: u32) -> crate::domain::gate::GateOutcome {
    let listing = Listing(vec![source("src/a.py")]);
    let settings = CrapSettings { max, reports: vec!["cov.lcov".to_owned()], conventional: Err("Pip".to_owned()) };
    CrapGate { name: "crap".to_owned(), settings, files, sources: &listing, measures }.execute(Path::new("/p"))
}

fn function(start: u32, end: u32, complexity: u32) -> Function {
    Function { start_line: start, end_line: end, start_column: 1, complexity }
}

#[test]
fn an_uncovered_complex_function_is_a_finding_and_a_covered_one_is_not() {
    let fake = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[2, 3, 12, 13], &[12, 13], &[]))], false)], &[("cov.lcov", 10)]);
    let measures = Measures(Ok(Some(vec![function(1, 5, 6), function(10, 15, 6)])));
    let outcome = crap(&fake, &measures, 10);
    assert_eq!((outcome.status, outcome.errors), (Status::Failed, 1));
    assert_eq!(outcome.summary, "2 function(s) scored, 1 above 10");
    assert_eq!(outcome.findings[0].message, "CRAP score 42 is above 10 (complexity 6, coverage 0%)");
    assert_eq!((outcome.findings[0].file.as_deref(), outcome.findings[0].line), (Some("src/a.py"), Some(1)));
    assert_eq!(crap(&fake, &measures, 50).status, Status::Passed);
}

#[test]
fn crap_refuses_what_it_cannot_score() {
    let fake = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[1], &[1], &[]))], false)], &[("cov.lcov", 10)]);
    let unparsed = crap(&fake, &Measures(Err("syntax".to_owned())), 10);
    assert_eq!(unparsed.summary, "src/a.py is named by a coverage report but cannot be parsed.");
    assert_eq!(crap(&fake, &Measures(Ok(None)), 10).summary, "0 function(s) scored, 0 above 10");
    let strangers = files(vec![report("cov.lcov", vec![("other.py", lines(&[1], &[1], &[]))], false)], &[("cov.lcov", 10)]);
    assert!(crap(&strangers, &Measures(Ok(None)), 10).summary.starts_with("The coverage reports name no project source file."));
}

struct Members(Vec<SourceFile>, Option<Vec<PathBuf>>);

impl SourceListing for Members {
    fn sources(&self, _: &Path) -> Vec<SourceFile> {
        self.0.clone()
    }

    fn members(&self, _: &Path) -> Option<Vec<PathBuf>> {
        self.1.clone()
    }
}

fn crap_of(listing: &Members) -> crate::domain::gate::GateOutcome {
    let fake = files(vec![report("cov.lcov", vec![("src/a.py", lines(&[2, 3], &[2, 3], &[]))], false)], &[("cov.lcov", 10)]);
    let settings = CrapSettings { max: 5, reports: vec!["cov.lcov".to_owned()], conventional: Err("Pip".to_owned()) };
    let measures = Measures(Ok(Some(vec![function(1, 5, 6)])));
    CrapGate { name: "crap".to_owned(), settings, files: &fake, sources: listing, measures: &measures }.execute(Path::new("/p"))
}

#[test]
fn only_the_files_of_the_declared_members_are_scored_and_an_untested_member_file_fails() {
    let sources = vec![source("src/a.py"), source("src/untested.py"), source("testdata/fixture.py")];
    let members = Some(vec![PathBuf::from("/p/src")]);
    let scored = crap_of(&Members(sources.clone(), members));
    assert_eq!((scored.summary.as_str(), scored.findings.iter().map(|f| f.file.clone().unwrap_or_default()).collect::<Vec<_>>()), ("2 function(s) scored, 2 above 5", vec!["src/a.py".to_owned(), "src/untested.py".to_owned()]));
    let everything = crap_of(&Members(sources, None));
    assert_eq!(everything.summary, "3 function(s) scored, 3 above 5");
}
