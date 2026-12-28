//! #1406: the never-returning functions of each TypeScript file are kept between runs. A warm run
//! that reads them reports what a cold run reports after every edit of a sequence, and parses only
//! the edited file for them.

use crate::edited_project::{Edit, Project};
use crate::python_facts::reported;

const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"typescript.no-unreachable\", \"javascript.no-unreachable\"]\n";
const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.{ts,js}\"]\n";

const FAIL: &str = "export function fail(message: string): never {\n  throw new Error(message);\n}\n";
const FAIL_PLAIN: &str = "export function fail(message: string) {\n  throw new Error(message);\n}\n";
const HALT: &str = "export function halt(message: string): never {\n  throw new Error(message);\n}\n";
const FAIL_BROKEN: &str = "export function fail(message: string): never {\n  throw new Error(message);\n}\nexport function (\n";
const STOP: &str = "export const stop = (): never => {\n  throw new Error();\n};\n";
/// The line after `fail` is unreachable when `fail` never returns.
const PICK: &str = "import { fail } from \"./fail\";\n\nexport function pick(kind: string): number {\n  fail(kind);\n  return 1;\n}\n";
const PICK_HALT: &str = "import { halt } from \"./fail\";\n\nexport function pick(kind: string): number {\n  halt(kind);\n  return 1;\n}\n";
const PICK_MOVED: &str = "import { fail } from \"./errors/fail\";\n\nexport function pick(kind: string): number {\n  fail(kind);\n  return 1;\n}\n";
const HALTING: &str = "import { stop } from \"./stop\";\n\nexport function halting(): number {\n  stop();\n  return 1;\n}\n";
/// A JavaScript file does not know that `fail` never returns; its own dead line is reported.
const SCRIPT: &str = "import { fail } from \"./fail\";\n\nexport function run(kind) {\n  fail(kind);\n  return 1;\n}\n\nexport function dead() {\n  return 2;\n  dead();\n}\n";

fn project() -> Project {
    Project::new(&[("ward.toml", CONFIGURATION), ("ward-rules.toml", RULES), ("fail.ts", FAIL), ("stop.ts", STOP), ("pick.ts", PICK), ("halting.ts", HALTING), ("script.js", SCRIPT)])
}

/// The files the index parsed in the run that logged `log`; none when no run read them.
fn parsed(log: &str) -> Option<usize> {
    let events: Vec<&str> = log.lines().filter(|line| line.contains("event=node-project-facts ")).collect();
    assert!(events.len() <= 1, "the JavaScript lowering reads no file: {log}");
    events.first().and_then(|line| line.split(" parsed=").nth(1)?.split_whitespace().next()?.parse().ok())
}

/// Applies `edits`, checks warm and cold, and gives what the warm run parsed for the index.
fn step(project: &Project, edits: &[Edit], expected: &[&str], what: &str) -> Option<usize> {
    edits.iter().for_each(|edit| project.apply(edit));
    let (found, _, log) = project.run();
    let (cold, _) = project.cold().check();
    assert_eq!(found, cold, "{what}: warm and cold differ");
    assert_eq!(reported(&found), expected, "{what}: {found:?}");
    parsed(&log)
}

#[test]
fn typescript_never_returning_functions_give_a_warm_run_what_a_cold_run_finds() {
    let project = project();
    let all: &[&str] = &["halting.ts", "pick.ts", "script.js"];
    let without_pick: &[&str] = &["halting.ts", "script.js"];
    assert_eq!(step(&project, &[], all, "base"), Some(2));

    assert_eq!(step(&project, &[Edit::Prepend("fail.ts", "// a note\n")], all, "a comment in the declarer"), Some(1));
    assert_eq!(step(&project, &[Edit::Prepend("pick.ts", "// a note\n")], all, "a comment in the user"), Some(0));
    assert_eq!(step(&project, &[Edit::Prepend("script.js", "// a note\n")], all, "a comment in the script"), Some(0));

    step(&project, &[Edit::Write("fail.ts", FAIL_PLAIN)], without_pick, "the return type removed");
    step(&project, &[Edit::Write("fail.ts", FAIL)], all, "the return type restored");
    step(&project, &[Edit::Write("fail.ts", HALT)], without_pick, "the function renamed");
    assert_eq!(step(&project, &[Edit::Write("pick.ts", PICK_HALT)], all, "its user follows"), Some(0));
    step(&project, &[Edit::Write("fail.ts", FAIL), Edit::Write("pick.ts", PICK)], all, "the name back");

    let moved = [Edit::Write("errors/fail.ts", FAIL), Edit::Remove("fail.ts")];
    assert_eq!(step(&project, &moved, without_pick, "the module moved"), Some(1));
    step(&project, &[Edit::Write("pick.ts", PICK_MOVED)], all, "its importer follows");
    step(&project, &[Edit::Write("fail.ts", FAIL), Edit::Remove("errors/fail.ts"), Edit::Write("pick.ts", PICK)], all, "moved back");

    let broken: &[&str] = &["fail.ts", "halting.ts", "script.js"];
    step(&project, &[Edit::Write("fail.ts", FAIL_BROKEN)], broken, "a file that stops parsing");
    assert_eq!(step(&project, &[Edit::Prepend("stop.ts", "// a note\n")], broken, "another edit while it is broken"), Some(2));
    step(&project, &[Edit::Write("fail.ts", FAIL)], all, "the file repaired");
}
