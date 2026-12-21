//! `path-injection` and the guards that prove a path is inside a folder or a name is in a fixed
//! collection: each recognised guard clears the flow, and each near miss is still reported.
use super::common::lines;

const HEAD: &str = "import os
from pathlib import Path
from flask import Flask, request, send_file

app = Flask(__name__)
BASE = Path(\"/srv/tasks\")
ALLOWED = (\"a.txt\", \"b.txt\")


def make():
    return (\"a.txt\", \"b.txt\")


@app.route(\"/f\")
def view():
    name = request.args.get(\"n\")
    other = os.path.join(BASE, name)
    target = os.path.realpath(os.path.join(BASE, name))
";

fn reported(body: &str) -> bool {
    !lines("path-injection", &format!("{HEAD}{body}")).is_empty()
}

/// The sink is reached only when the condition holds.
fn inside(condition: &str) -> String {
    format!("    if {condition}:\n        return send_file(target)\n    return \"no\"\n")
}

/// The sink is reached only when the condition that exits is false.
fn past(condition: &str) -> String {
    format!("    if {condition}:\n        raise ValueError(name)\n    return send_file(target)\n")
}

/// The sink of the raw name is reached only when the condition holds.
fn member(condition: &str) -> String {
    format!("    if {condition}:\n        return send_file(os.path.join(\"/srv\", name))\n    return \"no\"\n")
}

fn check(cases: &[(String, bool)]) {
    for (body, expected) in cases {
        assert_eq!(reported(body), *expected, "{body}");
    }
}

#[test]
fn an_unguarded_path_is_reported() {
    assert!(reported("    return send_file(target)\n"));
}

#[test]
fn a_prefix_that_ends_with_a_separator_proves_the_path_is_inside() {
    let prefixes = ["BASE + os.sep", "BASE + os.path.sep", "BASE + \"/\"", "BASE + '/'"];
    let mut cases = Vec::new();
    for prefix in prefixes {
        cases.push((past(&format!("not target.startswith({prefix})")), false));
        cases.push((past(&format!("not str(target).startswith({prefix})")), false));
        cases.push((inside(&format!("target.startswith({prefix})")), false));
        cases.push((inside(&format!("str(target).startswith({prefix})")), false));
    }
    check(&cases);
}

#[test]
fn a_prefix_test_that_is_no_proof_of_containment_is_reported() {
    let cases = [
        // `/srv/tasks-other` starts with `/srv/tasks`.
        past("not target.startswith(BASE)"),
        past("not str(target).startswith(BASE)"),
        inside("target.startswith(BASE)"),
        // The test must be a `startswith` call that ends with the separator.
        past("not target.endswith(BASE + os.sep)"),
        inside("target.endswith(BASE + os.sep)"),
        // Only `str(path)` wraps the path of the test; another call may change it.
        past("not unrelated(target).startswith(BASE + os.sep)"),
        inside("unrelated(target).startswith(BASE + os.sep)"),
        // Exiting when the path starts with the base proves it is outside.
        past("target.startswith(BASE + os.sep)"),
        past("str(target).startswith(BASE + os.sep)"),
    ];
    check(&cases.map(|body| (body, true)));
}

#[test]
fn the_base_among_the_parents_proves_the_path_is_inside() {
    check(&[
        (inside("BASE in target.parents"), false),
        (past("BASE not in target.parents"), false),
    ]);
}

#[test]
fn a_parents_test_with_another_shape_is_reported() {
    let cases = [
        // Exiting when the base is a parent proves the path is inside only the other way round.
        past("BASE in target.parents"),
        inside("BASE not in target.parents"),
        inside("BASE == target.parents"),
        past("name == BASE in target.parents"),
        // Another condition joined to the test can leave the branch without the proof.
        inside("name or BASE in target.parents"),
        past("name and BASE not in target.parents"),
        inside("not BASE in target.parents"),
    ];
    check(&cases.map(|body| (body, true)));
}

#[test]
fn relative_to_in_a_try_with_exiting_handlers_proves_the_path_is_inside() {
    let body = "    try:\n        target.relative_to(BASE)\n    except ValueError:\n        raise\n    return send_file(target)\n";
    check(&[(body.to_owned(), false)]);
}

#[test]
fn a_try_that_does_not_prove_containment_is_reported() {
    let guard = |statement: &str, handler: &str, path: &str| {
        format!("    try:\n        {statement}\n    except ValueError:\n        {handler}\n    return send_file({path})\n")
    };
    let cases = [
        // A handler that falls through lets the path reach the sink.
        guard("target.relative_to(BASE)", "print(name)", "target"),
        // `is_relative_to` returns a flag and never raises.
        guard("target.is_relative_to(BASE)", "raise", "target"),
        // `relative_to` with no base proves nothing.
        guard("target.relative_to()", "raise", "target"),
        // A path that is not resolved still holds `..`.
        guard("other.relative_to(BASE)", "raise", "other"),
    ];
    check(&cases.map(|body| (body, true)));
}

#[test]
fn a_name_in_a_fixed_collection_is_a_proof_and_another_collection_is_none() {
    check(&[
        (member("name in ALLOWED"), false),
        (member("name in make()"), false),
        (member("name in app.config[\"K\"]"), false),
        (member("name in app.config.ALLOWED"), false),
        (member("name in make().extra"), true),
        (member("name in make(name)"), true),
        (member("name in app.config[\"K\" + name]"), true),
        (member("name in app.config[\"K\"].extra"), true),
        (member("name in app.config[\"K\"][name]"), true),
        (member("name in config[\"K\"]"), true),
    ]);
}
