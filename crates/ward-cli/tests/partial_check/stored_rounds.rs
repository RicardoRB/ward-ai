//! #1406: a check after an edit takes each rule's rounds of summaries from the last full check and analyses only the
//! methods whose inputs differ. These edits are made without a full check between them, so the stored rounds get older,
//! and every check after them must report what a check with no cache reports.
use crate::edited_project::{Edit, Project};
use crate::project::{Run, check, project};
use std::fs;
use std::path::{Path, PathBuf};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const PYTHON: &str = "preset = \"none\"\ninclude = [\"python.path-injection\"]";

/// The check after an edit of `paths` with the stored rounds, which must report what it reports without a cache.
fn agrees(warm: &Project, paths: &[&str], what: &str) -> Run {
    let alone = check(&warm.cold(), paths);
    let partial = check(warm, paths);
    assert_eq!(partial.findings, alone.findings, "{what}: with and without the stored rounds the check differs\n{}", partial.log);
    assert_eq!(partial.output, alone.output, "{what}: the errors differ");
    partial
}

/// What the rounds of `run` say they did: `reused` or `ignored`, and how many methods they touched.
fn rounds(run: &Run) -> Vec<(&str, usize)> {
    let events = run.log.lines().filter_map(|line| line.split("event=taint-rounds outcome=").nth(1));
    events.map(|event| (event.split_whitespace().next().unwrap_or_default(), count(event, "touched="))).collect()
}

fn count(event: &str, name: &str) -> usize {
    event.split(name).nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|number| number.parse().ok()).unwrap_or_default()
}

fn reused(run: &Run) -> bool {
    rounds(run).iter().any(|(outcome, _)| *outcome == "reused")
}

const WEB: (&str, &str) = ("web.py", "from flask import request\n\nfrom steps import outer\n\n\ndef read():\n    with open(outer(request.args.get(\"file\"))) as handle:\n        return handle.read()\n");
const STEPS: &str = "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return value\n";

fn flask(steps: &'static str) -> Project {
    let warm = project("**/*.py", PYTHON, "", &[WEB, ("steps.py", steps)]);
    check(&warm, &[]);
    warm
}

#[test]
fn a_comment_above_a_method_of_another_file_keeps_the_places_of_a_full_check() {
    let warm = flask(STEPS);
    warm.apply(&Edit::Prepend("steps.py", "# a comment that moves every place of this file\n"));
    warm.apply(&Edit::Prepend("web.py", "# and of this one\n"));
    let partial = agrees(&warm, &["web.py", "steps.py"], "comment");
    let full = check(&warm.cold(), &[]);
    assert_eq!(partial.findings, full.after_an_edit_of(&["web.py", "steps.py"]));
    assert!(!partial.findings.is_empty() && reused(&partial), "{partial:?}");
}

#[test]
fn a_method_chain_that_needs_more_or_fewer_rounds_agrees() {
    let chain = "def outer(value):\n    return first(value)\n\n\ndef first(value):\n    return second(value)\n\n\ndef second(value):\n    return third(value)\n\n\ndef third(value):\n    return value\n";
    let recursion = "def outer(value):\n    if value:\n        return outer(value)\n    return inner(value)\n\n\ndef inner(value):\n    if value:\n        return outer(value)\n    return value\n";
    let cut = "def outer(value):\n    return inner(value)\n\n\ndef inner(value):\n    return \"fixed\"\n";
    let warm = flask(STEPS);
    let mut found = Vec::new();
    for (what, text) in [("longer", chain), ("shorter", STEPS), ("recursive", recursion), ("cut", cut), ("restored", STEPS)] {
        warm.write("steps.py", text);
        let partial = agrees(&warm, &["web.py", "steps.py"], what);
        assert!(reused(&partial), "{what}: {}", partial.log);
        found.push(!partial.findings.is_empty());
    }
    assert!(!found[3], "a source that no longer reaches the sink is gone: {found:?}");
    // the same edits, with the rounds stored from the longest run
    warm.write("steps.py", chain);
    check(&warm, &[]);
    for (what, text) in [("from longer to shorter", STEPS), ("from longer to cut", cut), ("from longer to recursive", recursion)] {
        warm.write("steps.py", text);
        agrees(&warm, &["web.py", "steps.py"], what);
    }
}

/// Removing the method that a chain ends in leaves its callers, whose graphs are as they were, with what their stored
/// summaries said of it: they are analysed again because the name they call has other methods.
#[test]
fn a_method_removed_under_an_unchanged_caller_takes_its_source_with_it() {
    let steps = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Steps {\n    public static String outer(HttpServletRequest request) {\n        return Steps.middle(request);\n    }\n\n    public static String middle(HttpServletRequest request) {\n        return Source.wanted(request);\n    }\n}\n";
    let source = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Source {\n    public static String wanted(HttpServletRequest request) {\n        return request.getParameter(\"cmd\");\n    }\n}\n";
    let empty = "package shop;\n\npublic class Source {\n}\n";
    let shell = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Shell {\n    public void run(HttpServletRequest request) throws Exception {\n        Runtime.getRuntime().exec(Steps.outer(request));\n    }\n}\n";
    let (steps_path, source_path, shell_path) = ("src/main/java/shop/Steps.java", "src/main/java/shop/Source.java", "src/main/java/shop/Shell.java");
    let select = "preset = \"none\"\ninclude = [\"java.command-injection\"]";
    let warm = project("**/*.java", select, "", &[(steps_path, steps), (source_path, source), (shell_path, shell)]);
    check(&warm, &[]);
    let paths = [shell_path, source_path];
    assert!(!agrees(&warm, &paths, "as it was").findings.is_empty());
    warm.write(source_path, empty);
    let partial = agrees(&warm, &paths, "removed");
    assert!(partial.findings.is_empty() && reused(&partial), "{partial:?}");
    warm.write(source_path, source);
    assert!(!agrees(&warm, &paths, "added back").findings.is_empty());
}

#[test]
fn mutual_recursion_across_files_agrees_when_its_source_goes() {
    let ping = "from flask import request\n\nfrom pong import pong\n\n\ndef ping(value):\n    if value:\n        return pong(value)\n    return request.args.get(\"file\")\n\n\ndef read():\n    with open(ping(\"x\")) as handle:\n        return handle.read()\n";
    let pong = "from ping import ping\n\n\ndef pong(value):\n    return ping(value)\n";
    let warm = project("**/*.py", PYTHON, "", &[("ping.py", ping), ("pong.py", pong)]);
    check(&warm, &[]);
    warm.write("pong.py", "def pong(value):\n    return value\n");
    agrees(&warm, &["ping.py", "pong.py"], "no recursion");
    warm.write("ping.py", &ping.replace("return request.args.get(\"file\")", "return \"fixed\""));
    let partial = agrees(&warm, &["ping.py", "pong.py"], "no source");
    assert!(partial.findings.is_empty(), "the taint of a recursive method shrinks: {partial:?}");
    warm.write("pong.py", pong);
    warm.write("ping.py", ping);
    agrees(&warm, &["ping.py", "pong.py"], "restored");
}

/// Edits of files that no method body of the edited file is in, which decide what its calls name.
fn resolution(glob: &str, rule: &str, files: &[(&str, &str)], sink: &str, edits: &[(&str, &str, &str)]) {
    let select = format!("preset = \"none\"\ninclude = [\"{rule}\"]");
    let warm = project(glob, &select, "", files);
    check(&warm, &[]);
    for (what, path, text) in edits {
        warm.write(path, text);
        let paths: Vec<&str> = if path == &sink { vec![sink] } else { vec![sink, path] };
        let partial = agrees(&warm, &paths, what);
        assert!(reused(&partial), "{what}: {}", partial.log);
    }
}

#[test]
fn a_rust_call_that_a_declaration_makes_a_project_call_or_a_library_call_agrees() {
    let own = "pub struct Db;\n\nimpl Db {\n    pub fn query(sql: String) -> usize {\n        sql.len()\n    }\n}\n";
    let without = "pub struct Db;\n";
    let other_type = "pub struct Db;\n\npub struct Spare;\n\nimpl Spare {\n    pub fn query(sql: String) -> usize {\n        sql.len()\n    }\n}\n";
    let web = "use crate::own::Db;\n\npub fn serve() {\n    Db::query(std::env::var(\"Q\").unwrap());\n}\n";
    let files = [CARGO, ("src/main.rs", "mod own;\nmod web;\n\nfn main() {}\n"), ("src/own.rs", own), ("src/web.rs", web)];
    let edits = [("method removed", "src/own.rs", without), ("another type", "src/own.rs", other_type), ("method back", "src/own.rs", own)];
    resolution("**/*.rs", "rust.sql-injection", &files, "src/web.rs", &edits);
}

#[test]
fn a_java_call_that_a_new_supertype_or_visibility_changes_agrees() {
    let base = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Base {\n    public static String wanted(HttpServletRequest request) {\n        return request.getParameter(\"cmd\");\n    }\n}\n";
    let child = "package shop;\n\npublic class Child {\n}\n";
    let extending = "package shop;\n\npublic class Child extends Base {\n}\n";
    let shell = "package shop;\n\nimport javax.servlet.http.HttpServletRequest;\n\npublic class Shell {\n    public void run(HttpServletRequest request) throws Exception {\n        Runtime.getRuntime().exec(Child.wanted(request));\n    }\n}\n";
    let hidden = base.replace("public static String wanted", "private static String wanted");
    let folder = "src/main/java/shop";
    let (base_path, child_path, shell_path) = (format!("{folder}/Base.java"), format!("{folder}/Child.java"), format!("{folder}/Shell.java"));
    let files = [(base_path.as_str(), base), (child_path.as_str(), child), (shell_path.as_str(), shell)];
    let edits = [("supertype added", child_path.as_str(), extending), ("hidden", base_path.as_str(), hidden.as_str()), ("shown", base_path.as_str(), base), ("supertype removed", child_path.as_str(), child)];
    resolution("**/*.java", "java.command-injection", &files, &shell_path, &edits);
}

#[test]
fn a_swift_call_that_an_extension_declares_agrees() {
    let package = ("Package.swift", "let package = Package(name: \"Shop\", targets: [.target(name: \"Core\")])\n");
    let shell = "import Foundation\n\nfunc run(_ url: URL) {\n    system(Web.wanted(url))\n}\n";
    let web = "import Foundation\n\nstruct Web {}\n";
    let declared = "import Foundation\n\nstruct Web {\n    static func wanted(_ url: URL) -> String {\n        return url.query ?? \"\"\n    }\n}\n";
    let extended = "import Foundation\n\nstruct Web {}\n\nextension Web {\n    static func wanted(_ url: URL) -> String {\n        return \"fixed\"\n    }\n}\n";
    let files = [package, ("Sources/Core/Web.swift", web), ("Sources/Core/Shell.swift", shell)];
    let edits = [("declared", "Sources/Core/Web.swift", declared), ("extension", "Sources/Core/Web.swift", extended), ("undeclared", "Sources/Core/Web.swift", web)];
    resolution("**/*.swift", "swift.command-injection", &files, "Sources/Core/Shell.swift", &edits);
}

/// The cache entries that hold stored rounds or their tables: a line with a digest and then a list.
fn stored_entries(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("cache").flatten() {
        let path = entry.path();
        if path.is_dir() {
            stored_entries(&path, found);
        } else if fs::read_to_string(&path).is_ok_and(|text| text.split_once('\n').is_some_and(|(_, body)| body.starts_with('['))) {
            found.push(path);
        }
    }
}

#[test]
fn stored_rounds_that_are_cut_short_or_of_another_rule_are_ignored() {
    let warm = flask(STEPS);
    let mut entries = Vec::new();
    stored_entries(&warm.0.join(".ward"), &mut entries);
    assert!(!entries.is_empty(), "the full check stores rounds");
    for path in &entries {
        let text = fs::read_to_string(path).expect("entry");
        fs::write(path, &text[..text.len() / 2]).expect("cut");
    }
    warm.apply(&Edit::Prepend("steps.py", "# edited\n"));
    let partial = agrees(&warm, &["web.py", "steps.py"], "cut entries");
    assert!(!reused(&partial) && rounds(&partial).iter().any(|(outcome, _)| *outcome == "ignored"), "{}", partial.log);
    check(&warm, &[]);
    let rules = fs::read_to_string(warm.0.join("ward-rules.toml")).expect("rules");
    warm.write("ward-rules.toml", &rules.replace("python.path-injection\"", "python.path-injection\", \"python.command-injection\""));
    warm.apply(&Edit::Prepend("steps.py", "# edited again\n"));
    let partial = agrees(&warm, &["web.py", "steps.py"], "another selection");
    assert!(!partial.findings.is_empty(), "{partial:?}");
}

/// The stored tables of methods: entries whose list starts with a list, the names of the methods.
fn tables(warm: &Project) -> Vec<(PathBuf, String)> {
    let mut entries = Vec::new();
    stored_entries(&warm.0.join(".ward"), &mut entries);
    let read = |path: PathBuf| fs::read_to_string(&path).ok().map(|text| (path, text));
    entries.into_iter().filter_map(read).filter(|(_, text)| text.split_once('\n').is_some_and(|(_, body)| body.starts_with("[["))).collect()
}

#[test]
fn a_full_check_writes_over_the_table_of_the_last_one_and_another_table_is_not_read() {
    let warm = flask(STEPS);
    let [(path, first)] = &tables(&warm)[..] else { panic!("one table: {:?}", tables(&warm)) };
    warm.write("steps.py", &STEPS.replace("return value", "return value + \"\""));
    check(&warm, &[]);
    let [(again, second)] = &tables(&warm)[..] else { panic!("one table: {:?}", tables(&warm)) };
    assert!(again == path && second != first, "the changed method is in the table that took the place of the first");
    assert!(reused(&agrees(&warm, &["web.py", "steps.py"], "current table")));
    fs::write(path, first).expect("table");
    let partial = agrees(&warm, &["web.py", "steps.py"], "the table of another run");
    assert!(!reused(&partial) && !partial.findings.is_empty(), "{}", partial.log);
}

#[path = "stored_rounds/sequences.rs"]
mod sequences;
