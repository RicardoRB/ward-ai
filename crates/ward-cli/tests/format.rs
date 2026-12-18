//! Scenarios of #1045 through the real binary: `ward format` and `ward format --check` on Python
//! files. The expected text, JSON and exit codes were written by the 0.12.4 binary on the same
//! fixture (`fixtures/format`).
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Project(PathBuf);

impl Project {
    /// A copy of the fixture with an (empty) `.git` folder that marks the project root.
    fn new() -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/format");
        let dir = std::env::temp_dir().join(format!("ward-format-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        copy(&fixture, &dir);
        fs::create_dir(dir.join(".git")).expect("git folder");
        // Written here: git may rewrite the line endings or the mark of a committed fixture.
        fs::write(dir.join("crlf.py"), b"x=1\r\ny=2\r\n").expect("crlf fixture");
        fs::write(dir.join("bom.py"), b"\xEF\xBB\xBFx=1\n").expect("bom fixture");
        Project(fs::canonicalize(dir).expect("temp dir"))
    }

    fn ward(&self, args: &[&str]) -> Run {
        let out = Command::new(env!("CARGO_BIN_EXE_ward"))
            .arg("format")
            .args(args)
            .current_dir(&self.0)
            .output()
            .expect("run ward");
        Run::of(&out)
    }

    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.0.join(path)).expect("read")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Run {
    stdout: String,
    stderr: String,
    code: i32,
}

impl Run {
    fn of(out: &Output) -> Run {
        Run {
            stdout: String::from_utf8(out.stdout.clone()).expect("utf-8"),
            stderr: String::from_utf8(out.stderr.clone()).expect("utf-8"),
            code: out.status.code().expect("exit code"),
        }
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create");
    for entry in fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy");
        }
    }
}

const REFUSED: &str = "refused bad.py:1: input has a syntax error\n";
const NEEDS: &str = "needs formatting bom.py:1\nneeds formatting crlf.py:1\nneeds formatting needs.py:1\nneeds formatting sub/inner.py:2\n";

#[test]
fn check_reports_each_file_that_needs_formatting_and_refuses_the_unsafe_one() {
    let project = Project::new();
    let run = project.ward(&["--check"]);
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), (NEEDS, REFUSED, 2));
    assert_eq!(project.read("needs.py"), b"x=1\n");
}

#[test]
fn check_json_lists_every_file_with_status_line_and_reason() {
    let run = Project::new().ward(&["--check", "--format", "json"]);
    let expected = r#"{"files":[{"path":"bad.py","status":"refused","line":1,"reason":"input has a syntax error"},{"path":"bom.py","status":"needs-formatting","line":1,"reason":"file is not formatted"},{"path":"crlf.py","status":"needs-formatting","line":1,"reason":"file is not formatted"},{"path":"needs.py","status":"needs-formatting","line":1,"reason":"file is not formatted"},{"path":"ok.py","status":"unchanged","line":0,"reason":""},{"path":"sub/inner.py","status":"needs-formatting","line":2,"reason":"file is not formatted"}]}
"#;
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), (expected, "", 2));
}

#[test]
fn format_writes_the_files_and_keeps_line_endings_and_byte_order_marks() {
    let project = Project::new();
    let run = project.ward(&[]);
    let written = "formatted bom.py\nformatted crlf.py\nformatted needs.py\nformatted sub/inner.py\n";
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), (written, REFUSED, 2));
    assert_eq!(project.read("needs.py"), b"x = 1\n");
    assert_eq!(project.read("crlf.py"), b"x = 1\r\ny = 2\r\n");
    assert_eq!(project.read("bom.py"), b"\xEF\xBB\xBFx = 1\n");
    assert_eq!(project.read("sub/inner.py"), b"if x:\n    y = 1\n");
    assert_eq!(project.read("sub/off.py"), b"x=1\n");
    assert_eq!(project.read("bad.py"), b"def f(:\n  pass\n");
}

#[test]
fn a_second_run_writes_nothing_and_a_clean_check_exits_zero() {
    let project = Project::new();
    project.ward(&[]);
    let again = project.ward(&[]);
    assert_eq!((again.stdout.as_str(), again.stderr.as_str(), again.code), ("", REFUSED, 2));
    let clean = project.ward(&["--check", "ok.py", "needs.py", "--format", "json"]);
    let expected = r#"{"files":[{"path":"needs.py","status":"unchanged","line":0,"reason":""},{"path":"ok.py","status":"unchanged","line":0,"reason":""}]}
"#;
    assert_eq!((clean.stdout.as_str(), clean.code), (expected, 0));
}

#[test]
fn a_named_file_or_folder_narrows_the_run_and_check_exits_one() {
    let project = Project::new();
    let file = project.ward(&["--check", "needs.py"]);
    assert_eq!((file.stdout.as_str(), file.stderr.as_str(), file.code), ("needs formatting needs.py:1\n", "", 1));
    let folder = project.ward(&["--check", "sub"]);
    assert_eq!((folder.stdout.as_str(), folder.code), ("needs formatting sub/inner.py:2\n", 1));
}

#[test]
fn a_run_from_a_folder_uses_the_project_root() {
    let project = Project::new();
    let run = project.ward(&["--check", "-C", "sub"]);
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), (NEEDS, REFUSED, 2));
}

#[test]
fn paths_that_match_no_file_or_leave_the_project_are_errors() {
    let project = Project::new();
    for (path, message) in [
        ("nosuch.py", "ward format: No formattable file at nosuch.py.\n"),
        ("readme.txt", "ward format: No formattable file at readme.txt.\n"),
        ("sub/off.py", "ward format: No formattable file at sub/off.py.\n"),
    ] {
        let run = project.ward(&[path]);
        assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), ("", message, 2), "{path}");
    }
    let outside = project.ward(&["../x.py"]);
    // The project folder and the named path are joined with the platform separator.
    let named = ["/../x.py is outside the project.\n", "\\../x.py is outside the project.\n"];
    assert!(outside.stderr.starts_with("ward format: ") && named.iter().any(|end| outside.stderr.ends_with(end)), "{}", outside.stderr);
    assert_eq!(outside.code, 2);
}

#[test]
fn an_error_is_json_on_stdout_when_json_is_asked() {
    let run = Project::new().ward(&["--format", "json", "nosuch.py"]);
    let expected = "{\"files\":[],\"error\":\"No formattable file at nosuch.py.\"}\n";
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), (expected, "", 2));
}

#[test]
fn an_unknown_output_format_is_refused_before_anything_runs() {
    let project = Project::new();
    let run = project.ward(&["--format", "xml"]);
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), ("", "ward format: --format must be text or json\n", 2));
    assert_eq!(project.read("needs.py"), b"x=1\n");
}

#[test]
fn an_invalid_editorconfig_value_is_an_error_naming_file_section_and_key() {
    let project = Project::new();
    fs::write(project.0.join(".editorconfig"), "[*.py]\nindent_size = wide\n").expect("write");
    let run = project.ward(&["--check"]);
    let message = "ward format: Invalid formatting option in .editorconfig, section [*.py], key indent_size: expected a whole number of at least 1.\n";
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), ("", message, 2));
}

#[test]
fn editorconfig_options_change_the_output() {
    let project = Project::new();
    fs::write(project.0.join(".editorconfig"), "[*.py]\nindent_size = 2\nend_of_line = crlf\ninsert_final_newline = false\n").expect("write");
    project.ward(&["sub/inner.py"]);
    assert_eq!(project.read("sub/inner.py"), b"if x:\r\n  y = 1");
}

#[test]
fn a_file_that_is_not_utf_8_is_a_failure() {
    let project = Project::new();
    fs::write(project.0.join("latin.py"), b"x = '\xE9'\n").expect("write");
    let run = project.ward(&["latin.py"]);
    assert_eq!(run.stdout, "");
    assert!(run.stderr.starts_with("failed latin.py: Could not read ") && run.stderr.ends_with("latin.py as UTF-8.\n"), "{}", run.stderr);
    assert_eq!(run.code, 2);
}

#[test]
fn a_script_that_cannot_be_parsed_is_refused_like_a_python_file() {
    let project = Project::new();
    fs::write(project.0.join("broken.ts"), "export const value: number = ;\n").expect("ts");
    fs::write(project.0.join("broken.js"), "function run( {\n  return 1;\n}\n").expect("js");
    let run = project.ward(&["--check", "broken.ts", "broken.js"]);
    assert_eq!(run.code, 2, "{}{}", run.stdout, run.stderr);
    // The line of a JavaScript error is tree-sitter's, one before ANTLR's here; the reason is the same.
    assert!(run.stderr.contains("refused broken.ts:1: input has a syntax error\n"), "{}", run.stderr);
    assert!(run.stderr.starts_with("refused broken.js:"), "{}", run.stderr);
}

#[test]
fn files_of_the_exclude_list_of_ward_rules_are_left_alone_by_check_and_by_write() {
    let project = Project::new();
    fs::write(project.0.join("ward-rules.toml"), "version = 1\n[exclude]\npaths = [\"needs.py\", \"sub/**\", \"*.py.bak\"]\n").expect("rules");
    let run = project.ward(&["--check"]);
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), ("needs formatting bom.py:1\nneeds formatting crlf.py:1\n", REFUSED, 2));
    project.ward(&[]);
    assert_eq!(project.read("needs.py"), b"x=1\n");
    assert_eq!(project.read("sub/inner.py"), b"if x:\n  y=1\n");
    assert_eq!(project.read("bom.py"), b"\xEF\xBB\xBFx = 1\n");
}

#[test]
fn a_bad_exclude_list_stops_ward_format_naming_the_key() {
    let project = Project::new();
    fs::write(project.0.join("ward-rules.toml"), "version = 1\n[exclude]\npaths = 3\n").expect("rules");
    let run = project.ward(&["--check"]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("[exclude] paths: expected a list of glob strings"), "{}", run.stderr);
}

#[test]
fn ward_format_reads_the_rules_file_that_the_ward_gate_names() {
    let project = Project::new();
    fs::write(project.0.join("ward.toml"), "version = 2\n[checks.ward]\nuses = \"ward\"\nrules-file = \"config/rules.toml\"\n").expect("ward.toml");
    fs::create_dir(project.0.join("config")).expect("config");
    fs::write(project.0.join("config/rules.toml"), "version = 1\n[exclude]\npaths = [\"needs.py\", \"sub/**\"]\n").expect("rules");
    let run = project.ward(&["--check"]);
    assert_eq!((run.stdout.as_str(), run.stderr.as_str(), run.code), ("needs formatting bom.py:1\nneeds formatting crlf.py:1\n", REFUSED, 2));
}
