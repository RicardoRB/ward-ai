//! #1406: a Rust file is edited and then edited back to a text that a run has already missed. No
//! load of the compiler facts starts early for such a text, and every check after an edit reports what
//! a check without a cache reports. `rust_early_load` covers the load of a new text.

use crate::edited_project::Project;
use crate::project::project;
use crate::ward_run::{parse_report, run_check_with};
use serde_json::Value;

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const MAIN: (&str, &str) = ("src/main.rs", "mod other;\nmod own;\nmod plain;\n\nfn main() {}\n");
const OTHER: (&str, &str) = ("src/other.rs", "pub fn make() -> u8 {\n    1\n}\n");
/// The declarations of another file after they change: the borrowed value is no longer `Send`.
const OTHER_CHANGED: &str = "pub fn make() -> std::rc::Rc<u8> {\n    std::rc::Rc::new(1)\n}\n";
/// A file whose rule asks the facts for the type of the borrowed value, before and after an edit.
const ASKS: (&str, &str) = (
    "fn take<T: Send>(_: T) {}\n\npub fn read() {\n    take(&crate::other::make());\n}\n",
    "fn take<T: Send>(_: T) {}\n\npub fn read() {\n    take(&crate::other::make());\n    take(&crate::other::make());\n}\n",
);
/// A file whose rules ask for no fact, since it does not parse, before and after an edit.
const ASKS_NOTHING: (&str, &str) = ("pub struct Plain {{{\n", "pub struct Plain {{{{\n");

/// Logged when a load starts, early or once the misses are known.
const STARTS: &str = "event=rust_facts_prefetch_started";

/// The report without what a cache changes, whether the run started the load early and its log.
fn checked(project: &Project, path: &str, jobs: &str) -> (Value, bool, String) {
    let (stdout, stderr) = run_check_with(&project.0, &["--verbose"], &["--jobs", jobs, "--profile", "edit", "--path", path]);
    let root = project.0.to_str().expect("path");
    let mut report = parse_report(&stdout.replace(root, "<ROOT>"), &stderr);
    report["project"].take();
    for check in report["checks"].as_array_mut().expect("checks") {
        check["durationMs"].take();
        check["files"]["analysed"].take();
        check["files"]["fromCache"].take();
        let summary = check["summary"].as_str().expect("summary");
        check["summary"] = summary.split(" file(s) analysed").next().and_then(|start| start.rsplit_once(", ")).map_or(summary, |(start, _)| start).into();
    }
    let ahead = stderr.lines().any(|line| line.contains("event=rust_facts_prefetch_started") && line.contains("ahead=true"));
    (report, ahead, stderr)
}

/// Checks `path` after it is written as `text`, against a check without a cache of the same files.
fn step(warm: &Project, path: &str, text: &str, jobs: &str) -> (Value, bool, String) {
    warm.write(path, text);
    let cold = checked(&warm.cold(), path, jobs).0;
    let run = checked(warm, path, jobs);
    assert_eq!(run.0, cold, "warm and cold differ for {path} with {jobs} jobs:\n{text}");
    run
}

fn findings(report: &Value) -> usize {
    report["checks"][0]["findings"].as_array().expect("findings").len()
}

/// The file at `path` is checked as `texts.0`, as `texts.1` and as `texts.0` again, and then once
/// more with a change of another file's declarations between the two edits. Gives the number of
/// findings of each check.
fn edited_back(path: &str, texts: (&str, &str), asks: bool, jobs: &str) -> Vec<usize> {
    let select = "preset = \"none\"\ninclude = [\"rust.needless-borrows-for-generic-args\"]";
    let warm = project("**/*.rs", select, "", &[CARGO, MAIN, OTHER, ("src/own.rs", ASKS.0), ("src/plain.rs", ASKS_NOTHING.0)]);
    let what = format!("{path} with {jobs} jobs");
    let first = step(&warm, path, texts.0, jobs);
    assert!(first.2.contains(STARTS) && (jobs != "1" || !first.1), "{what}: a new text starts a load, not early with one job: {}", first.2);
    let asked = first.2.contains(&format!("event=rust_facts_cache outcome=miss path={path}"));
    // With threads to spare the early load works out what the rules read of the file before it is
    // parsed, so also for a file that does not parse and that no rule then asks about.
    assert_eq!(asked, asks || jobs != "1", "{what}: the case is not the one it names: {}", first.2);
    let edited = step(&warm, path, texts.1, jobs);
    assert!(edited.2.contains(STARTS), "{what}: the edit is new: {}", edited.2);
    let back = step(&warm, path, texts.0, jobs);
    assert!(!back.2.contains(STARTS) && !back.2.contains("event=rust_facts_loaded"), "{what}: the edit back loads nothing: {}", back.2);
    let again = step(&warm, path, texts.1, jobs);
    assert!(!again.2.contains(STARTS) && !again.2.contains("event=rust_facts_loaded"), "{what}: a run missed this text too: {}", again.2);
    warm.write(OTHER.0, OTHER_CHANGED);
    let changed = step(&warm, path, texts.0, jobs);
    assert!(changed.2.contains(STARTS), "{what}: the other declarations make the text new again: {}", changed.2);
    [&first, &edited, &back, &again, &changed].iter().map(|run| findings(&run.0)).collect()
}

#[test]
fn a_rust_file_that_asked_for_facts_is_edited_back() {
    for jobs in ["2", "1"] {
        assert_eq!(edited_back("src/own.rs", ASKS, true, jobs), [1, 2, 1, 2, 0], "{jobs} jobs");
    }
}

#[test]
fn a_rust_file_that_asked_for_no_fact_is_edited_back() {
    for jobs in ["2", "1"] {
        assert_eq!(edited_back("src/plain.rs", ASKS_NOTHING, false, jobs), [1; 5], "{jobs} jobs");
    }
}
