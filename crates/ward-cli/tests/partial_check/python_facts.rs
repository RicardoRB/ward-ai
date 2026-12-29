//! #1406: the check after an edit of a Python file that uses a fact of another file, or declares
//! one, analyses that file alone and reports for it what the full check reports.

use crate::edited_project::Edit;
use crate::project::{check, project, step};

const STOP: &str = "from typing import NoReturn\n\n\ndef stop(message) -> NoReturn:\n    raise SystemExit(message)\n";
/// `value` may be unassigned unless `stop` never returns.
const PICK: &str = "from stop import stop\n\n\ndef pick(kind):\n    if kind == \"a\":\n        value = 1\n    else:\n        stop(\"bad kind\")\n    return value\n";
const ERRORS: &str = "class AppFailure(Exception):\n    pass\n\n\nclass ChildFailure(AppFailure):\n    pass\n";
const HANDLE: &str = "from errors import AppFailure, ChildFailure\n\n\ndef handle(run):\n    try:\n        run()\n    except ChildFailure:\n        raise\n    except AppFailure:\n        pass\n";

const KINDS: &str = "from enum import Enum\n\n\nclass Kind(str, Enum):\n    small = \"small.webp\"\n";
const KINDS_MEMBER: &str = "from enum import Enum\n\n\nclass Kind(str, Enum):\n    small = \"small.webp\"\n    large = \"large.webp\"\n";
const ROUTES: &str = "from fastapi import FastAPI\nfrom fastapi.responses import FileResponse\n\nfrom kinds import Kind\n\napp = FastAPI()\n\n\n@app.get(\"/kind/{kind}\")\nasync def typed(kind: Kind):\n    return FileResponse(kind.value)\n";

#[test]
fn the_check_after_an_edit_reads_the_stored_facts_of_the_other_python_files() {
    let project = project(
        "**/*.py",
        "preset = \"none\"\ninclude = [\"python.path-injection\", \"python.try-except-raise\", \"python.possibly-used-before-assignment\"]",
        "",
        &[("stop.py", STOP), ("pick.py", PICK), ("errors.py", ERRORS), ("handle.py", HANDLE), ("kinds.py", KINDS), ("routes.py", ROUTES)],
    );
    assert_eq!(check(&project, &[]).findings, Vec::<serde_json::Value>::new());

    // The file that uses a fact, after its declarer changed without a check of its own.
    let plain = Edit::Write("stop.py", "def stop(message):\n    raise SystemExit(message)\n");
    let (user, _) = step(&project, &[plain, Edit::Prepend("pick.py", "# a note\n")], &["pick.py"], "the user of a function");
    assert_eq!((user.analysed, user.findings.len()), (1, 1), "{user:?}");

    let (declarer, _) = step(&project, &[Edit::Write("stop.py", STOP), Edit::Prepend("stop.py", "# annotated again\n")], &["stop.py"], "the declarer of a function");
    assert_eq!((declarer.analysed, declarer.findings.len()), (1, 0), "{declarer:?}");

    let unrelated = "class AppFailure(Exception):\n    pass\n\n\nclass ChildFailure(Exception):\n    pass\n";
    let (user, _) = step(&project, &[Edit::Write("errors.py", unrelated), Edit::Prepend("handle.py", "# a note\n")], &["handle.py"], "the user of a class");
    assert_eq!((user.analysed, user.findings.len()), (1, 1), "{user:?}");

    let (declarer, full) = step(&project, &[Edit::Write("errors.py", ERRORS), Edit::Prepend("errors.py", "# one derives from the other\n")], &["errors.py"], "the declarer of a class");
    assert_eq!((declarer.analysed, declarer.findings.len(), full.findings.len()), (1, 0, 0), "{declarer:?}");

    let (declarer, _) = step(&project, &[Edit::Write("kinds.py", KINDS_MEMBER)], &["kinds.py"], "an enum member added");
    assert_eq!((declarer.analysed, declarer.findings.len()), (1, 0), "{declarer:?}");
    let (user, _) = step(&project, &[Edit::Prepend("routes.py", "# a note\n")], &["routes.py"], "the user of an enum");
    assert_eq!((user.analysed, user.findings.len()), (1, 0), "{user:?}");

    let moved = [
        Edit::Write("shared/errors.py", ERRORS),
        Edit::Remove("errors.py"),
        Edit::Write("handle.py", "from shared.errors import AppFailure, ChildFailure\n\n\ndef handle(run):\n    try:\n        run()\n    except ChildFailure:\n        raise\n    except AppFailure:\n        pass\n"),
    ];
    let (_, full) = step(&project, &moved, &["shared/errors.py", "handle.py"], "a module moved");
    assert_eq!(full.findings.len(), 0, "{full:?}");

    let (broken, _) = step(&project, &[Edit::Write("shared/errors.py", "class AppFailure(Exception:\n")], &["shared/errors.py"], "a file that stops parsing");
    assert!(broken.rules().contains("syntax"), "{broken:?}");
    let (user, _) = step(&project, &[Edit::Prepend("handle.py", "# a note\n")], &["handle.py"], "the user of a broken file");
    assert_eq!(user.findings.len(), 1, "{user:?}");
    let repaired = [Edit::Write("shared/errors.py", ERRORS), Edit::Prepend("shared/errors.py", "# repaired\n")];
    let (_, full) = step(&project, &repaired, &["shared/errors.py"], "the file repaired");
    assert_eq!(full.findings.len(), 0, "{full:?}");
}
