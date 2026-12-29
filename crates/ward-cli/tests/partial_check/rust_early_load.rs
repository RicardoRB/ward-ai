//! #1406: the check after an edit starts to load the compiler facts before it reads what the files
//! declare, when the edited Rust file has a text that no run has seen and a rule reads types.

use crate::edited_project::Project;
use crate::project::{Run, check, check_of, project};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const MAIN: (&str, &str) = ("src/main.rs", "mod own;\n\nfn main() {}\n");
const OWN: (&str, &str) = ("src/own.rs", "pub fn read() -> u8 {\n    1\n}\n");
const TYPES: &str = "rust.needless-borrows-for-generic-args";
const SYNTAX: &str = "rust.identity-op";

/// Logged by the calling thread when it starts the load ahead of the declarations.
const EARLY: &str = "early=true";

/// A project whose only Rust rule is `rule`, with `more` in its rule file and a Python file.
fn shop(rule: &str, more: &str) -> Project {
    let select = format!("preset = \"none\"\ninclude = [\"{rule}\"]\n{more}");
    project("**/*", &select, "\"ward-rules.toml\"", &[CARGO, MAIN, OWN, ("app.py", "x = 1\n")])
}

/// The check after `path` is written as `text`.
fn edited(project: &Project, path: &str, text: &str) -> Run {
    project.write(path, text);
    check(project, &[path])
}

fn starts(run: &Run) -> usize {
    run.log.matches("event=rust_facts_prefetch_started").count()
}

#[test]
fn a_new_text_starts_the_load_once_before_the_declarations_are_read() {
    let shop = shop(TYPES, "");
    let run = edited(&shop, OWN.0, "pub fn read() -> u8 {\n    2\n}\n");
    let early = run.log.find(EARLY).unwrap_or_else(|| panic!("no early load: {}", run.log));
    let declarations = run.log.find("event=rust_facts_surfaces").expect("declarations");
    assert!(early < declarations, "{}", run.log);
    assert_eq!(starts(&run), 1, "{}", run.log);
    let back = edited(&shop, OWN.0, "pub fn read() -> u8 {\n    2\n}\n");
    assert!(!back.log.contains(EARLY), "a text that a run has seen: {}", back.log);
}

/// No early load in the log of a run that its configuration did not stop.
fn without_early(run: &Run, what: &str) {
    assert!(run.log.contains("event=ward-gate rules=") && !run.log.contains(EARLY), "{what}: {}", run.log);
}

#[test]
fn no_early_load_for_a_file_that_the_run_does_not_analyse_alone_with_types() {
    let changed = "pub fn read() -> u8 {\n    3\n}\n";
    without_early(&edited(&shop(SYNTAX, ""), OWN.0, changed), "no rule reads types");
    without_early(&edited(&shop(TYPES, ""), "app.py", "x = 2\n"), "another language");
    let excluded = shop(TYPES, "\n[exclude]\npaths = [\"src/own.rs\"]\n");
    assert!(edited(&excluded, MAIN.0, MAIN.1).log.contains(EARLY), "the other file is new");
    excluded.write(OWN.0, changed);
    without_early(&check(&excluded, &[MAIN.0]), "a new text in an excluded file that nobody names");
    let named = check(&excluded, &[OWN.0]);
    assert!(named.log.contains(EARLY), "a named file is analysed even when excluded: {}", named.log);
    without_early(&edited(&shop(TYPES, ""), OWN.0, &format!("// @generated\n{changed}")), "generated");
    let dense = format!("pub fn read() {{\n    let _ = [{}];\n}}\n", "1,".repeat(520_000));
    let run = edited(&shop(TYPES, ""), OWN.0, &dense);
    assert!(run.log.contains("event=source-skipped reason=too-complex"), "the file is over the limit: {}", run.log);
    without_early(&run, "over the work limit");
    let large = format!("pub fn read() {{}}\n// {}\n", "x".repeat(1_100_000));
    let run = edited(&shop(TYPES, ""), OWN.0, &large);
    assert!(run.log.contains("event=source-skipped reason=too-large"), "the file is over the size limit: {}", run.log);
    without_early(&run, "over the size limit");
}

#[test]
fn no_early_load_with_one_thread_or_when_the_whole_check_runs() {
    let shop_of = || {
        let shop = shop(TYPES, "");
        shop.write(OWN.0, "pub fn read() -> u8 {\n    4\n}\n");
        shop
    };
    without_early(&check_of(&shop_of(), Some("edit"), &[OWN.0], &["--jobs", "1"]), "one thread");
    without_early(&check_of(&shop_of(), Some("default"), &[OWN.0], &[]), "a path only filters the report");
    let configured = shop_of();
    without_early(&check(&configured, &["ward-rules.toml", OWN.0]), "a configuration file edit");
}

/// The findings and errors of the check after an edit of `OWN` as `text`, of a new project that
/// runs on `jobs` threads, and its log.
fn checked_with(text: &str, jobs: &str) -> (Vec<serde_json::Value>, String, String) {
    let shop = shop(TYPES, "");
    shop.write(OWN.0, text);
    let run = check_of(&shop, Some("edit"), &[OWN.0], &["--jobs", jobs]);
    (run.findings, run.output, run.log)
}

fn answers_worked_out(log: &str) -> usize {
    log.matches("event=rust_facts_cache outcome=miss path=src/own.rs").count()
}

#[test]
fn the_early_load_works_out_each_part_the_rules_ask_once_and_no_other() {
    let text = "fn take<T: Send>(_: T) {}\n\npub fn read() {\n    take(&1u8);\n}\n";
    let (early, serial) = (checked_with(text, "2"), checked_with(text, "1"));
    assert!(early.2.contains(EARLY), "{}", early.2);
    assert_eq!((answers_worked_out(&early.2), answers_worked_out(&serial.2)), (1, 1), "{}", early.2);
    assert_eq!((early.0, early.1), (serial.0, serial.1));
}

#[test]
fn a_new_text_that_does_not_parse_is_reported_as_with_one_thread() {
    let text = "pub fn read( {\n";
    let (early, serial) = (checked_with(text, "2"), checked_with(text, "1"));
    assert!(early.2.contains(EARLY), "{}", early.2);
    assert_eq!((early.0, early.1), (serial.0, serial.1), "{}", early.2);
}
