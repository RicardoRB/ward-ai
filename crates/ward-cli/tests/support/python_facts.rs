//! #1406: the facts of each Python file are kept between runs (the exception classes, enum classes
//! and functions that never return of the project). A warm run that reads them reports what a cold
//! run reports after every edit of a sequence, and parses only what changed for them.

use crate::configuration;
use crate::edited_project::{Edit, Project};

const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.path-injection\", \"python.try-except-raise\", \"python.possibly-used-before-assignment\"]\n";
const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.py\"]\n";

const ERRORS: &str = "class AppFailure(Exception):\n    pass\n";
const BASE: &str = "class Base:\n    pass\n";
const EXCEPTION_BASE: &str = "class Base(Exception):\n    pass\n";
const CHILD: &str = "from base import Base\nfrom errors import AppFailure\n\n\nclass ChildFailure(AppFailure):\n    pass\n\n\nclass Other(Base):\n    pass\n";
/// Reported unless `ChildFailure` derives from the class of the later clause.
const HANDLE: &str = "from child import ChildFailure\nfrom errors import AppFailure\n\n\ndef handle(run):\n    try:\n        run()\n    except ChildFailure:\n        raise\n    except AppFailure:\n        pass\n";
const HANDLE_BASE: &str = "from base import Base\nfrom child import Other\n\n\ndef handle(run):\n    try:\n        run()\n    except Other:\n        raise\n    except Base:\n        pass\n";
const STOP: &str = "from typing import NoReturn\n\n\ndef stop(message) -> NoReturn:\n    raise SystemExit(message)\n";
const STOP_PLAIN: &str = "def stop(message):\n    raise SystemExit(message)\n";
const FIRST: &str = "from stop import stop\n";
const FIRST_BROKEN: &str = "def stop(message):\n    print(message)\n";
const SECOND: &str = "from first import stop\n";
/// `value` may be unassigned unless `stop` never returns.
const PICK: &str = "from second import stop\n\n\ndef pick(kind):\n    if kind == \"a\":\n        value = 1\n    else:\n        stop(\"bad kind\")\n    return value\n";
const KINDS: &str = "from enum import Enum\n\n\nclass Kind(str, Enum):\n    small = \"small.webp\"\n";
const KINDS_MEMBER: &str = "from enum import Enum\n\n\nclass Kind(str, Enum):\n    small = \"small.webp\"\n    large = \"large.webp\"\n";
const KINDS_PLAIN: &str = "class Kind(str):\n    pass\n";
/// Only a parameter that is not an enum reaches the file response with what the request holds.
const ROUTES: &str = "from fastapi import FastAPI\nfrom fastapi.responses import FileResponse\n\nfrom kinds import Kind\n\napp = FastAPI()\n\n\n@app.get(\"/kind/{kind}\")\nasync def typed(kind: Kind):\n    return FileResponse(kind.value)\n";

fn project() -> Project {
    Project::new(&[
        ("ward.toml", CONFIGURATION),
        ("ward-rules.toml", RULES),
        ("errors.py", ERRORS),
        ("base.py", BASE),
        ("child.py", CHILD),
        ("handle.py", HANDLE),
        ("handle_base.py", HANDLE_BASE),
        ("stop.py", STOP),
        ("first.py", FIRST),
        ("second.py", SECOND),
        ("pick.py", PICK),
        ("kinds.py", KINDS),
        ("routes.py", ROUTES),
    ])
}

/// The files the analyses parsed for the project facts in the run that logged `log`.
fn parsed(log: &str) -> usize {
    let events = log.lines().filter(|line| line.contains("event=python-project-facts "));
    events.filter_map(|line| line.split(" parsed=").nth(1)?.split_whitespace().next()?.parse::<usize>().ok()).sum()
}

/// The files that have a finding, sorted.
pub(crate) fn reported(findings: &[String]) -> Vec<String> {
    let mut files: Vec<String> = findings
        .iter()
        .map(|finding| {
            let finding: serde_json::Value = serde_json::from_str(finding).expect("finding");
            finding["file"].as_str().unwrap_or_default().to_owned()
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

/// Applies `edits`, checks warm and cold, and gives the files with findings and what the warm run
/// logged.
fn step(project: &Project, edits: &[Edit], expected: &[&str], what: &str) -> String {
    edits.iter().for_each(|edit| project.apply(edit));
    let (found, _, log) = project.run();
    let (cold, _) = project.cold().check();
    assert_eq!(found, cold, "{what}: warm and cold differ");
    assert_eq!(reported(&found), expected, "{what}: {found:?}");
    log
}

#[test]
fn python_project_facts_give_a_warm_run_what_a_cold_run_finds() {
    let project = project();
    let handled: &[&str] = &["handle_base.py"];
    step(&project, &[], handled, "base");

    let log = step(&project, &[Edit::Prepend("errors.py", "# a note\n")], handled, "comment");
    assert_eq!(parsed(&log), 1, "only the edited file is parsed: {log}");

    step(&project, &[Edit::Write("base.py", EXCEPTION_BASE)], &[], "a base changed in another file");
    step(&project, &[Edit::Write("base.py", BASE)], handled, "the base restored");
    step(&project, &[Edit::Write("errors.py", "class Renamed(Exception):\n    pass\n")], &["handle.py", "handle_base.py"], "an exception class renamed");
    step(&project, &[Edit::Write("errors.py", ERRORS)], handled, "the exception class back");

    step(&project, &[Edit::Write("stop.py", STOP_PLAIN)], &["handle_base.py", "pick.py"], "no longer never returning");
    step(&project, &[Edit::Write("stop.py", STOP)], handled, "never returning again");
    step(&project, &[Edit::Write("first.py", FIRST_BROKEN)], &["handle_base.py", "pick.py"], "the chain broken");
    step(&project, &[Edit::Write("first.py", FIRST)], handled, "the chain restored");

    step(&project, &[Edit::Write("kinds.py", KINDS_MEMBER)], handled, "an enum member added");
    step(&project, &[Edit::Write("kinds.py", KINDS_PLAIN)], &["handle_base.py", "routes.py"], "no longer an enum");
    step(&project, &[Edit::Write("kinds.py", KINDS)], handled, "an enum again");

    let both: &[&str] = &["handle.py", "handle_base.py"];
    step(&project, &[Edit::Write("errors/all.py", ERRORS), Edit::Remove("errors.py")], both, "a module moved");
    let moved_child = "from base import Base\nfrom errors.all import AppFailure\n\n\nclass ChildFailure(AppFailure):\n    pass\n\n\nclass Other(Base):\n    pass\n";
    let moved_handle = "from child import ChildFailure\nfrom errors.all import AppFailure\n\n\ndef handle(run):\n    try:\n        run()\n    except ChildFailure:\n        raise\n    except AppFailure:\n        pass\n";
    step(&project, &[Edit::Write("child.py", moved_child), Edit::Write("handle.py", moved_handle)], handled, "its importers follow");
    step(&project, &[Edit::Write("errors.py", ERRORS), Edit::Remove("errors/all.py"), Edit::Write("child.py", CHILD), Edit::Write("handle.py", HANDLE)], handled, "moved back");

    step(&project, &[Edit::Write("child.py", "class ChildFailure(:\n")], &["child.py", "handle.py", "handle_base.py"], "a file that stops parsing");
    step(&project, &[Edit::Write("child.py", CHILD)], handled, "the file repaired");
}

const PYTHON_NEVER_HOME: &str = "from typing import NoReturn\n\n\ndef fail(msg) -> NoReturn:\n    raise SystemExit(msg)\n";
const PYTHON_NEVER_PLAIN: &str = "def fail(msg):\n    raise SystemExit(msg)\n";
const PYTHON_NEVER_USER: &str = "from util import fail\n\n\ndef pick(kind):\n    if kind == \"a\":\n        value = 1\n    else:\n        fail(\"bad kind\")\n    return value\n";

#[test]
fn python_no_return_function_in_another_file_is_part_of_the_cache_key() {
    let warm = Project::new(&[("util.py", PYTHON_NEVER_HOME), ("app.py", PYTHON_NEVER_USER)]);
    for (path, text) in &configuration("**/*.py", "python.possibly-used-before-assignment") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert!(base.is_empty(), "the call ends the branch: {base:?}");
    for (name, text) in [("annotation removed", PYTHON_NEVER_PLAIN), ("annotation again", PYTHON_NEVER_HOME)] {
        warm.write("util.py", text);
        let (found, _) = warm.check();
        let (cold, _) = warm.cold().check();
        assert_eq!(found, cold, "{name}: warm and cold differ");
        assert_eq!(found.len(), usize::from(text == PYTHON_NEVER_PLAIN), "{name}: {found:?}");
    }
}
