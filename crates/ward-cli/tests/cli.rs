//! Scenarios of #1046 run through the real binary against golden files that the 0.12.x jar wrote
//! (`tests/golden/regenerate.sh`); `tests/golden/compare.sh <ward.jar>` runs the jar beside the binary.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Project(PathBuf);

impl Project {
    /// A copy of a fixture in a fresh directory, so the project root differs per test.
    fn from(fixture: &str) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let dir = std::env::temp_dir()
            .join(format!("ward-cli-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        copy(&tests.join("fixtures").join(fixture), &dir);
        Project(fs::canonicalize(dir).expect("temp dir"))
    }

    fn ward(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ward"))
            .args(args)
            .current_dir(&self.0)
            .env_remove("WARD_JOBS")
            .output()
            .expect("run ward")
    }

    /// The stdout of a run with the project directory and the run times normalised.
    fn normalised(&self, args: &[&str]) -> (String, i32) {
        let out = self.ward(args);
        (normalise(&stdout(&out), &self.0), out.status.code().expect("exit code"))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("utf-8 stdout")
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("utf-8 stderr")
}

/// The normalisation of crates/ward-parity: `<ROOT>` for the directory, zero for every `durationMs`.
fn normalise(text: &str, root: &Path) -> String {
    let mut text = text.to_owned();
    for form in root_forms(root) {
        // JSON writes a Windows path with doubled backslashes.
        text = text.replace(&form.replace('\\', "\\\\"), "<ROOT>").replace(&form, "<ROOT>");
    }
    // A path under the root uses the platform separator; the goldens were written with `/`.
    let text = text.replace("<ROOT>\\\\", "<ROOT>/").replace("<ROOT>\\", "<ROOT>/");
    let mut result = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find("\"durationMs\":") {
        let (head, tail) = rest.split_at(at + "\"durationMs\":".len());
        result.push_str(head);
        result.push('0');
        rest = tail.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    without_file_counts(&(result + rest))
}

/// The text without the file counts of the `ward` gate (#1199): the goldens are the 0.12.4 output,
/// which has none, and the counts of a run depend on its cache (`agent.rs` tests them).
fn without_file_counts(text: &str) -> String {
    let patterns = [
        r#",\s*"files":\{"analysed":\d+,"fromCache":\d+,"skipped":\d+,"skippedByReason":\{[^}]*\}\}"#,
        r"(?m)^[A-Za-z][^\n:]*: \d+ file\(s\) analysed[^\n]*\n",
        r", \d+ file\(s\) analysed, \d+ read from the cache(, \d+ skipped \([^)]*\))?",
    ];
    patterns.iter().fold(text.to_owned(), |text, pattern| regex::Regex::new(pattern).expect("pattern").replace_all(&text, "").into_owned())
}

/// The root as the test made it and as the binary prints it: Windows runners give the
/// temporary folder in its short 8.3 form, and the binary prints the long canonical one.
fn root_forms(root: &Path) -> Vec<String> {
    let given = root.to_str().expect("utf-8 path").to_owned();
    let canonical = fs::canonicalize(root)
        .map(|path| path.to_string_lossy().trim_start_matches(r"\\?\").to_owned())
        .unwrap_or_else(|_| given.clone());
    // The longer form first: replacing `C:\x` inside `\\?\C:\x` would leave the prefix behind.
    let mut forms = if canonical == given { vec![given] } else { vec![canonical, given] };
    forms.sort_by_key(|form| std::cmp::Reverse(form.len()));
    forms
}

/// A golden file with the version of the jar that wrote it replaced by this binary's version.
fn golden(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name))
        .unwrap_or_else(|e| panic!("golden {name}: {e}"))
        .replace("0.12.4", env!("CARGO_PKG_VERSION"))
}

fn assert_run(args: &[&str], golden_file: &str, exit: i32) {
    assert_fixture_run("commands", args, golden_file, exit);
}

fn assert_python(args: &[&str], golden_file: &str, exit: i32) {
    assert_fixture_run("python", args, golden_file, exit);
}

fn assert_fixture_run(fixture: &str, args: &[&str], golden_file: &str, exit: i32) {
    let (text, code) = Project::from(fixture).normalised(args);
    assert_eq!(text, golden(golden_file), "stdout of ward {args:?}");
    assert_eq!(code, exit, "exit code of ward {args:?}");
}

#[test]
fn help_texts_equal_the_jar_except_the_jobs_default() {
    let project = Project::from("commands");
    for (args, file) in [
        (vec!["--help"], "help-root.txt"),
        (vec!["check", "--help"], "help-check.txt"),
        (vec!["format", "--help"], "help-format.txt"),
        (vec!["-h"], "help-root.txt"),
        (vec!["check", "-h"], "help-check.txt"),
    ] {
        let out = project.ward(&args);
        assert_eq!(stdout(&out), golden(file), "ward {args:?}");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(stderr(&out), "");
    }
}

#[test]
fn version_is_printed_like_the_jar_with_the_binary_version() {
    let out = Project::from("commands").ward(&["--version"]);
    assert_eq!(stdout(&out), golden("version.txt"));
}

#[test]
fn default_profile_text_report_with_a_failing_gate() {
    assert_run(&["check"], "check-default.txt", 1);
}

#[test]
fn pre_push_profile_text_report() {
    assert_run(&["check", "--profile", "pre-push"], "check-pre-push.txt", 1);
}

#[test]
fn json_of_a_project_of_command_gates_equals_the_jar() {
    assert_run(&["check", "--format", "json"], "check-default.json", 1);
}

#[test]
fn json_goes_to_stdout_only() {
    let out = Project::from("commands").ward(&["check", "--format", "json"]);
    assert_eq!(stderr(&out), "");
    assert!(stdout(&out).starts_with("{\"schemaVersion\":2,"));
}

#[test]
fn partial_check_narrows_skips_and_runs_in_full() {
    assert_run(
        &["check", "--profile", "edit", "--path", "src/app.py", "--format", "json"],
        "check-edit-one-path.json",
        0,
    );
    assert_run(
        &["check", "--profile", "edit", "--path", "docs/index.md", "--path", "docs/b.md"],
        "check-edit-docs.txt",
        0,
    );
    assert_run(
        &["check", "--profile", "edit", "--path", "lint.cfg", "--format", "json"],
        "check-edit-full.json",
        0,
    );
}

#[test]
fn named_gates_ignore_profiles_and_the_enabled_flag() {
    assert_run(&["check", "--gate", "lint,off", "--format", "json"], "check-named.json", 0);
}

#[test]
fn fail_fast_reports_the_gates_after_the_failure_as_not_run() {
    assert_run(&["check", "--fail-fast", "--format", "json"], "check-fail-fast.json", 1);
}

#[test]
fn severity_info_shows_the_captured_output() {
    assert_run(&["check", "--severity", "info"], "check-severity-info.txt", 1);
    assert_run(&["check", "--severity", "info", "--format", "json"], "check-severity-info.json", 1);
}

#[test]
fn unknown_profile_is_an_error_with_json_on_stdout_and_the_message_on_stderr() {
    let project = Project::from("commands");
    let out = project.ward(&["check", "--profile", "nope", "--format", "json"]);
    assert_eq!(normalise(&stdout(&out), &project.0), golden("check-unknown-profile.json"));
    assert_eq!(
        stderr(&out),
        "ward: Unknown profiles [nope]. Available profiles: [default, pre-push, edit]\n"
    );
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn unknown_gate_is_an_error() {
    let project = Project::from("commands");
    let out = project.ward(&["check", "--gate", "nope"]);
    assert_eq!(stdout(&out), golden("check-unknown-gate.txt"));
    assert_eq!(
        stderr(&out),
        "ward: Unknown gates [nope]. Available checks: [ok, bad, off, lint, docs]\n"
    );
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn usage_errors_print_the_message_and_the_usage_on_stderr_and_exit_2() {
    let project = Project::from("commands");
    for (args, message) in [
        (vec!["check", "--bogus"], "Unknown option: '--bogus'"),
        (vec!["check", "extra"], "Unmatched argument at index 1: 'extra'"),
        (vec!["check", "--format"], "Missing required parameter for option '--format' (<format>)"),
        (
            vec!["check", "--gate", "ok", "--profile", "default"],
            "--gate cannot be combined with --profile",
        ),
        (vec!["check", "--learn-after", "0"], "--learn-after must be at least 1"),
        (vec!["check", "--output", "x.json"], "--output requires --format json or --format sarif"),
    ] {
        let out = project.ward(&args);
        let err = stderr(&out);
        assert!(err.starts_with(&format!("{message}\nUsage: ward check ")), "{args:?}: {err}");
        assert!(err.ends_with(&golden("help-check.txt").split_once("Usage: ward check ")
            .map(|(_, rest)| rest.to_owned()).expect("usage")));
        assert_eq!(stdout(&out), "");
        assert_eq!(out.status.code(), Some(2));
    }
}

#[test]
fn a_command_that_cannot_start_is_unavailable_with_a_prerequisite() {
    let project = Project::from("unavailable");
    let out = project.ward(&["check", "--format", "json"]);
    let json = stdout(&out);
    assert!(json.contains("\"name\":\"missing\",\"type\":\"missing\",\"status\":\"UNAVAILABLE\""), "{json}");
    assert!(json.contains(
        "\"prerequisite\":{\"kind\":\"executable\",\"executable\":\"no-such-binary-xyz\",\
         \"remediation\":\"Install no-such-binary-xyz or add it to PATH.\"}"
    ));
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&project.ward(&["check"]));
    assert!(text.contains("✗ missing — unavailable\n"), "{text}");
    assert!(text.contains("Command:\nno-such-binary-xyz\nInstall no-such-binary-xyz or add it to PATH.\n"));
}

#[test]
fn native_gates_are_reported_as_not_available_yet_and_never_pass() {
    let project = Project::from("native");
    let out = project.ward(&["check", "--format", "json"]);
    let json = stdout(&out);
    for gate in ["ward", "format", "secrets", "trust"] {
        assert!(json.contains(&format!("\"name\":\"{gate}\"")), "{json}");
    }
    assert!(json.contains("\"status\":\"UNAVAILABLE\""));
    assert!(json.contains("not available in the Rust build yet"), "{json}");
    // The ward gate runs natively once a JDK gives the Java and Kotlin type facts, so only trust is checked.
    assert!(!json.contains("\"name\":\"trust\",\"type\":\"dependency-trust\",\"status\":\"PASSED\""), "{json}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn the_dependency_gates_run_offline_on_a_project_without_dependencies() {
    let project = Project::from("dependencies");
    let out = project.ward(&["check", "--offline", "--format", "json"]);
    let json = stdout(&out);
    for gate in ["policy", "licenses", "vulnerabilities"] {
        assert!(json.contains(&format!("\"name\":\"{gate}\"")), "{json}");
    }
    assert!(!json.contains("UNAVAILABLE") && !json.contains("EXECUTION_ERROR"), "{json}");
    assert_eq!(out.status.code(), Some(0), "{json}");
}

#[test]
fn the_document_commands_have_the_help_of_the_jar() {
    assert_run(&["sbom", "--help"], "help-sbom.txt", 0);
    assert_run(&["licenses", "--help"], "help-licenses.txt", 0);
}

#[test]
fn sbom_and_licenses_list_the_pinned_packages_to_stdout_or_a_file() {
    let project = Project::from("documents");
    let sbom = project.ward(&["sbom", "--name", "app"]);
    let text = stdout(&sbom);
    assert!(text.contains("pkg:pypi/alpha@1.0") && text.contains("\"name\": \"app\""), "{text}");
    assert_eq!(sbom.status.code(), Some(0));
    let file = project.0.join("bom.json");
    assert_eq!(project.ward(&["sbom", "-o", "bom.json", "--scopes", "runtime"]).status.code(), Some(0));
    assert!(fs::read_to_string(file).expect("sbom file").contains("pkg:pypi/alpha@1.0"));
    let notice = project.ward(&["licenses"]);
    assert!(stdout(&notice).contains("alpha"), "{}", stdout(&notice));
}

#[test]
fn the_document_commands_report_bad_scopes_and_missing_projects_with_exit_code_two() {
    let project = Project::from("documents");
    let out = project.ward(&["sbom", "--scopes", "bogus"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("ward sbom: --scopes must name scopes from [runtime, provided, test, development], not 'bogus'"));
    let empty = std::env::temp_dir().join(format!("ward-cli-nodocs-{}", std::process::id()));
    fs::create_dir_all(&empty).expect("dir");
    let none = Command::new(env!("CARGO_BIN_EXE_ward")).args(["licenses"]).current_dir(&empty).output().expect("run ward");
    let _ = fs::remove_dir_all(&empty);
    assert_eq!(none.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&none.stderr).contains("ward licenses: No supported project detected in "));
}

#[test]
fn the_vulnerabilities_group_has_the_help_and_usage_of_the_jar_and_needs_a_project() {
    assert_run(&["vulnerabilities", "update", "--help"], "help-vulnerabilities-update.txt", 0);
    let project = Project::from("documents");
    let usage = project.ward(&["vulnerabilities"]);
    assert_eq!((usage.status.code(), stderr(&usage)), (Some(2), golden("help-vulnerabilities.txt")));
    let empty = std::env::temp_dir().join(format!("ward-cli-novuln-{}", std::process::id()));
    fs::create_dir_all(&empty).expect("dir");
    let none = Command::new(env!("CARGO_BIN_EXE_ward")).args(["vulnerabilities", "update"]).current_dir(&empty).output().expect("run ward");
    let _ = fs::remove_dir_all(&empty);
    assert_eq!(none.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&none.stderr).contains("ward vulnerabilities update: No supported project detected in "));
}

#[test]
fn output_writes_the_json_to_a_file_and_the_text_to_stdout() {
    let project = Project::from("commands");
    let file = project.0.join("report.json");
    let out = project.ward(&["check", "--format", "json", "--output", "report.json"]);
    assert_eq!(normalise(&stdout(&out), &project.0), golden("check-default.txt"));
    let json = normalise(&fs::read_to_string(file).expect("report"), &project.0);
    assert_eq!(json, golden("check-default.json"));
}

#[test]
fn a_directory_without_a_project_is_an_error() {
    let dir = std::env::temp_dir().join(format!("ward-cli-empty-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("dir");
    let out = Command::new(env!("CARGO_BIN_EXE_ward"))
        .args(["check", "-C"])
        .arg(&dir)
        .output()
        .expect("run");
    assert_eq!(stderr(&out), format!("ward: No supported project detected in {}.\n", dir.display()));
    assert_eq!(out.status.code(), Some(2));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn the_ward_and_format_gates_report_findings_sections_and_counts_like_the_jar() {
    assert_python(&["check"], "python-check.txt", 1);
    assert_python(&["check", "--format", "json"], "python-check.json", 1);
    assert_python(&["check", "--format", "sarif"], "python-sarif.json", 1);
}

#[test]
fn max_findings_caps_the_listed_findings_and_zero_lists_all() {
    assert_python(&["check", "--max-findings", "2"], "python-max-findings.txt", 1);
    assert_python(&["check", "--max-findings", "2", "--format", "json"], "python-max-findings.json", 1);
    assert_python(&["check", "--max-findings", "0", "--format", "json"], "python-max-findings-all.json", 1);
}

#[test]
fn severity_decides_which_findings_are_listed() {
    assert_python(&["check", "--severity", "error", "--max-findings", "1"], "python-severity-error.txt", 1);
    assert_python(&["check", "--severity", "info", "--format", "json"], "python-severity-info.json", 1);
}

#[test]
fn the_edit_profile_reports_only_the_findings_of_the_edited_files() {
    assert_python(&["check", "--profile", "edit", "--path", "m2.py", "--format", "json"], "python-edit-one-file.json", 1);
    assert_python(
        &["check", "--profile", "edit", "--path", "m2.py", "--path", "unformatted.py"],
        "python-edit-two-files.txt",
        1,
    );
    assert_python(&["check", "--profile", "edit", "--path", "README.md", "--format", "json"], "python-edit-other-file.json", 0);
}

#[test]
fn a_ward_check_with_a_classpath_file_that_cannot_be_read_is_a_configuration_error() {
    let project = Project::from("python");
    let toml = project.0.join("ward.toml");
    let text = fs::read_to_string(&toml).expect("ward.toml");
    fs::write(&toml, text.replace("uses = \"ward\"\n", "uses = \"ward\"\njava-classpath = \"missing.txt\"\n")).expect("write");
    let (report, code) = project.normalised(&["check", "--gate", "ward"]);
    assert!(report.contains("java-classpath") && report.contains("missing.txt"), "{report}");
    assert_eq!(code, 1);
}

#[test]
fn a_rule_whose_check_is_not_ported_is_an_execution_error_never_a_pass() {
    let project = Project::from("python");
    fs::write(project.0.join("ward-rules.toml"), "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"python.no-such-rule\"]\n").expect("write");
    let (report, code) = project.normalised(&["check", "--gate", "ward"]);
    assert!(report.contains("rule configuration error(s)") || report.contains("✗ ward"), "{report}");
    assert_eq!(code, 1);
}

#[test]
fn a_rules_file_that_selects_both_rules_of_a_contradicting_pair_is_rejected() {
    let project = Project::from("python");
    let rules = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"java.array-trailing-comma\", \"java.no-array-trailing-comma\"]\n";
    fs::write(project.0.join("ward-rules.toml"), rules).expect("write");
    let (report, code) = project.normalised(&["check", "--gate", "ward"]);
    let expected = "\"ward:java/array-trailing-comma\" and \"ward:java/no-array-trailing-comma\" contradict each other (one requires the trailing comma, the other forbids it); exclude one of them";
    assert!(report.contains(expected), "{report}");
    assert_eq!(code, 1);
}

#[test]
fn an_unknown_key_of_a_ward_check_is_a_configuration_error() {
    let project = Project::from("python");
    let toml = project.0.join("ward.toml");
    let text = fs::read_to_string(&toml).expect("ward.toml");
    fs::write(&toml, text.replace("uses = \"ward\"\n", "uses = \"ward\"\ncolour = 1\n")).expect("write");
    let out = project.ward(&["check"]);
    assert!(stderr(&out).starts_with("ward: 'checks.ward.colour' is not a key of an analysis check. Supported keys: ["), "{}", stderr(&out));
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn sarif_equals_the_jar_for_findings_capped_lists_edits_and_unavailable_gates() {
    assert_run(&["check", "--format", "sarif"], "check-sarif.json", 1);
    assert_python(&["check", "--format", "sarif", "--severity", "info", "--max-findings", "1"], "python-sarif-info-capped.json", 1);
    assert_python(&["check", "--profile", "edit", "--path", "m2.py", "--format", "sarif"], "python-sarif-edit.json", 1);
}

#[test]
fn sarif_to_a_file_prints_the_text_report_and_a_failed_check_prints_no_sarif() {
    let project = Project::from("python");
    let out = project.ward(&["check", "--format", "sarif", "--output", "r.sarif"]);
    assert!(stdout(&out).contains("Quality Gate: FAILED"));
    let log = fs::read_to_string(project.0.join("r.sarif")).expect("report");
    assert!(log.starts_with("{\"$schema\":\"https://json.schemastore.org/sarif-2.1.0.json\",\"version\":\"2.1.0\""), "{log}");
    let bad = project.ward(&["check", "--format", "sarif", "--gate", "nope"]);
    assert_eq!((stdout(&bad).as_str(), bad.status.code()), ("", Some(2)));
}

#[test]
fn detect_names_the_project_like_the_jar() {
    assert_fixture_run("python", &["detect"], "detect-python.txt", 0);
    assert_run(&["detect"], "detect-commands.txt", 0);
    assert_run(&["detect", "--help"], "help-detect.txt", 0);
}

#[test]
fn detect_in_a_directory_without_a_project_fails_with_the_jars_message() {
    let project = Project::from("python");
    for file in ["pyproject.toml", "ward.toml"] {
        fs::remove_file(project.0.join(file)).expect("remove");
    }
    let (text, code) = project.normalised(&["detect"]);
    assert_eq!((text, code), (golden("detect-none.txt"), 1));
}

#[test]
fn detect_takes_a_directory() {
    let project = Project::from("python");
    let (text, code) = project.normalised(&["detect", "-C", "."]);
    assert_eq!((text, code), (golden("detect-python.txt"), 0));
}

fn loop_run(fixture: &str, args: &[&str]) -> (String, i32) {
    Project::from(fixture).normalised(args)
}

#[test]
fn loop_runs_the_agent_then_the_checks_until_they_pass_like_the_jar() {
    let fixed = ["loop", "x", "--agent-command", "sh -c 'touch fixed'"];
    assert_eq!(loop_run("loop", &fixed), ("PASSED after 1 iteration(s): All quality gates passed.\n".to_owned(), 0));
    let twice = ["loop", "x", "--agent-command", "sh -c '[ -f marker ] && touch fixed; touch marker'"];
    assert_eq!(loop_run("loop", &twice).0, "PASSED after 2 iteration(s): All quality gates passed.\n");
    let stuck = loop_run("loop", &["loop", "x", "--agent-command", "true", "--max-iterations", "2"]);
    assert_eq!(stuck, ("MAX_ITERATIONS_REACHED after 2 iteration(s): Maximum iterations reached.\n".to_owned(), 1));
}

#[test]
fn loop_ends_with_the_agent_error_or_the_timeout_of_the_agent() {
    assert_eq!(loop_run("loop", &["loop", "x", "--agent-command", "false"]), ("AGENT_ERROR after 1 iteration(s): Agent failed.\n".to_owned(), 1));
    assert_eq!(loop_run("loop", &["loop", "x", "--agent-command", "no-such-agent-xyz"]).0, "AGENT_ERROR after 1 iteration(s): Agent failed.\n");
    let slow = ["loop", "x", "--agent-command", "sh -c 'sleep 5'", "--timeout-seconds", "1"];
    assert_eq!(loop_run("loop", &slow), ("TIMEOUT after 1 iteration(s): Agent timeout.\n".to_owned(), 1));
}

#[test]
fn loop_refuses_a_dirty_working_tree_unless_it_is_allowed() {
    let project = Project::from("loop");
    let git = ward_native_gates::infrastructure::process::git_command().args(["init", "-q"]).current_dir(&project.0).status().expect("git");
    assert!(git.success());
    fs::write(project.0.join("untracked"), "").expect("file");
    let (text, code) = project.normalised(&["loop", "x", "--agent-command", "true"]);
    assert_eq!((text.as_str(), code), ("GATE_ERROR after 0 iteration(s): Refusing to start with a dirty working tree.\n", 1));
    let allowed = project.normalised(&["loop", "x", "--agent-command", "sh -c 'touch fixed'", "--allow-dirty"]);
    assert_eq!(allowed, ("PASSED after 1 iteration(s): All quality gates passed.\n".to_owned(), 0));
}

#[test]
fn loop_without_a_project_is_a_gate_error_and_its_usage_errors_exit_2() {
    let project = Project::from("loop");
    for file in ["pyproject.toml", "ward.toml"] {
        fs::remove_file(project.0.join(file)).expect("remove");
    }
    let (text, code) = project.normalised(&["loop", "x", "--agent-command", "true"]);
    assert_eq!((text.as_str(), code), ("GATE_ERROR after 1 iteration(s): No supported project detected in <ROOT>.\n", 1));
    let usage = project.ward(&["loop", "x"]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&usage.stderr).starts_with("Missing required option: '--agent-command=<agentCommand>'\nUsage: ward loop"));
    assert_eq!(normalise(&stdout(&project.ward(&["loop", "--help"])), &project.0), golden("help-loop.txt"));
}

#[test]
fn rules_list_and_show_print_the_same_reports_as_the_jar() {
    let cases: [(&[&str], &str); 9] = [
        (&["rules", "list", "--language", "openapi"], "rules-list-openapi.txt"),
        (&["rules", "list", "--language", "swift", "--preset", "strict", "--format", "json"], "rules-list-swift-strict.json"),
        (&["rules", "list", "--category", "build"], "rules-list-build.txt"),
        (&["rules", "list", "--preset", "none", "--language", "android"], "rules-list-android-none.txt"),
        (&["rules", "show", "ward:java/cyclomatic-complexity"], "rules-show-integer.txt"),
        (&["rules", "show", "ward:java/cyclomatic-complexity", "--format", "json"], "rules-show-integer.json"),
        (&["rules", "show", "ward:csharp/command-injection", "--format", "json"], "rules-show-enum.json"),
        (&["rules", "show", "ward:build/minimum-build-tool-version"], "rules-show-build.txt"),
        (&["rules", "show", "ward:python/bare-except"], "rules-show-plain.txt"),
    ];
    for (args, file) in cases {
        assert_run(args, file, 0);
    }
}

#[test]
fn rules_help_and_usage_errors_exit_like_the_jar() {
    for (sub, file) in [("list", "help-rules-list.txt"), ("show", "help-rules-show.txt"), ("enable", "help-rules-enable.txt"), ("disable", "help-rules-disable.txt")] {
        assert_run(&["rules", sub, "--help"], file, 0);
    }
    let project = Project::from("commands");
    let usage = project.ward(&["rules"]);
    assert_eq!((usage.status.code(), stderr(&usage)), (Some(2), golden("help-rules.txt")));
    let unknown = project.ward(&["rules", "bogus"]);
    assert!(stderr(&unknown).starts_with("Unmatched argument at index 1: 'bogus'\nUsage: ward rules"));
    let missing = project.ward(&["rules", "show"]);
    assert!(stderr(&missing).starts_with("Missing required parameter: '<id>'\nUsage: ward rules show"));
    let extra = project.ward(&["rules", "show", "a", "b"]);
    assert!(stderr(&extra).starts_with("Unmatched argument at index 3: 'b'"));
    let format = project.ward(&["rules", "list", "--format", "xml"]);
    assert_eq!((format.status.code(), stderr(&format).as_str()), (Some(2), "ward rules list: --format must be text or json\n"));
}

#[test]
fn rules_enable_and_disable_edit_ward_rules_toml_like_the_jar() {
    let project = Project::from("commands");
    let file = project.0.join("ward-rules.toml");
    let run = |args: &[&str]| {
        let out = project.ward(args);
        (stdout(&out), stderr(&out), out.status.code().expect("exit"))
    };
    assert_eq!(run(&["rules", "enable", "ward:python/bare-except"]).0, "enabled ward:python/bare-except in ward-rules.toml\n");
    assert_eq!(fs::read_to_string(&file).expect("file"), "version = 1\n\n[select]\ninclude = [\"python.bare-except\"]\n");
    run(&["rules", "disable", "ward:java/cyclomatic-complexity", "ward:python/bare-except"]);
    assert_eq!(
        fs::read_to_string(&file).expect("file"),
        "version = 1\n\n[select]\nexclude = [\"java.cyclomatic-complexity\", \"python.bare-except\"]\ninclude = []\n"
    );
    let unknown = run(&["rules", "disable", "ward:java/nope"]);
    assert_eq!((unknown.1.as_str(), unknown.2), ("ward rules disable: unknown rule id \"ward:java/nope\"\n", 2));
    let selected = run(&["rules", "list", "--selected", "--language", "python"]);
    assert!(selected.0.contains("ward:python/") && !selected.0.contains("bare-except"));
}

/// Empty Java and Kotlin sources the detection reads. The test writes them, because the Java `ward`
/// gate checks every committed `.java` and `.kt` file outside `src/<set>/resources`.
const DETECT_SOURCES: [&str; 4] = [
    "maven-both/mod/src/main/kotlin/A.kt",
    "maven-both/src/main/java/A.java",
    "maven-modules/a/src/main/kotlin/K.kt",
    "maven-spring/src/main/kotlin/A.kt",
];

#[test]
fn detect_names_the_project_of_every_toolchain_like_the_jar() {
    let cases = [
        "maven-spring", "maven-both", "maven-modules:a", "gradle-android-mod", "node-turbo", "node-turbo:packages/a", "node-pnpmws",
        "node-pythonmember", "node-pythonmember:svc", "python-venv", "python-uvws", "python-uvws:pkgs/a", "cargo-ws", "cargo-ws:crates/a",
        "swiftpm", "xcode", "tuist", "dotnet-sln", "dotnet-sln:src/A", "sources-mixed", "go",
    ];
    for case in cases {
        let (fixture, sub) = case.split_once(':').unwrap_or((case, "."));
        let project = Project::from(&format!("detect/{fixture}"));
        fs::create_dir_all(project.0.join(".git")).expect("git dir");
        for source in DETECT_SOURCES.iter().filter_map(|s| s.strip_prefix(&format!("{fixture}/"))) {
            let file = project.0.join(source);
            fs::create_dir_all(file.parent().expect("parent")).expect("source dir");
            fs::write(file, "").expect("source file");
        }
        let start = project.0.join(sub);
        let out = project.ward(&["detect", "-C", start.to_str().expect("utf-8 path")]);
        let golden_file = format!("detect-{}.txt", case.replace([':', '/'], "-"));
        assert_eq!(normalise(&stdout(&out), &project.0), golden(&golden_file), "detect of {case}");
    }
}

#[test]
fn vulnerabilities_without_a_subcommand_prints_its_usage_like_the_jar() {
    let project = Project::from("commands");
    let usage = project.ward(&["vulnerabilities"]);
    assert_eq!((usage.status.code(), stderr(&usage)), (Some(2), golden("help-vulnerabilities.txt")));
    for (args, message) in [(["vulnerabilities", "--help"], "Unknown option: '--help'\n"), (["vulnerabilities", "bogus"], "Unmatched argument at index 1: 'bogus'\n")] {
        let out = project.ward(&args);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(stderr(&out), format!("{message}{}", golden("help-vulnerabilities.txt")));
    }
}

/// The violating and passing fixture of a C# rule, read where the Java build keeps it.
fn csharp_fixture(rule: &str, file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/rules/csharp").join(rule).join(file);
    fs::read_to_string(path).expect("C# rule fixture")
}

#[test]
fn the_ward_gate_runs_the_csharp_rules_with_taint_pragma_suppressions_and_syntax_errors() {
    let project = Project::from("detect/dotnet-sln");
    let write = |path: &str, text: &str| fs::write(project.0.join(path), text).expect("write");
    write("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n");
    write(
        "ward-rules.toml",
        "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.sql-injection\", \"csharp.field-not-private\"]\n",
    );
    write("src/A/Orders.cs", &csharp_fixture("sql-injection", "violating.cs"));
    write("src/A/Safe.cs", &csharp_fixture("sql-injection", "passing.cs"));
    write("src/A/Fields.cs", &csharp_fixture("field-not-private", "violating.cs"));
    write("src/A/Suppressed.cs", &csharp_fixture("field-not-private", "passing.cs"));
    write("src/A/Broken.cs", "class Broken { int x = ; }\n");
    let out = project.ward(&["check", "--format", "json", "--max-findings", "0"]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("JSON report");
    let ward = &report["checks"][0];
    assert_eq!(ward["name"], "ward", "{report}");
    let found: Vec<String> = ward["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|f| format!("{} {}:{}:{}", f["rule"].as_str().unwrap_or(""), f["file"].as_str().unwrap_or(""), f["line"], f["column"]))
        .collect();
    let mut expected: Vec<String> = ["9:23", "17:9", "25:16"].iter().map(|at| format!("ward:csharp/sql-injection src/A/Orders.cs:{at}")).collect();
    expected.extend(["3:5", "4:5", "5:5", "9:5", "10:5", "15:5", "18:5"].iter().map(|at| format!("ward:csharp/field-not-private src/A/Fields.cs:{at}")));
    // A file that does not parse gets one syntax finding and no rule finding; its column and
    // message come from tree-sitter, not ANTLR, as in every Rust frontend.
    let (broken, mut sorted): (Vec<String>, Vec<String>) = found.into_iter().partition(|f| f.contains("Broken.cs"));
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(broken[0].starts_with("syntax src/A/Broken.cs:1:"), "{broken:?}");
    sorted.sort();
    expected.sort();
    assert_eq!(sorted, expected, "{report}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn the_ward_gate_reads_the_exception_classes_of_the_other_modules() {
    let out = Project::from("python-project").ward(&["check"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("wrong.py:7:5 ward:python/try-except-raise"), "{text}");
    assert!(!text.contains("caught.py"), "{text}");
}

#[test]
fn the_gate_reports_duplicates_unused_definitions_and_taint_that_crosses_files() {
    let out = Project::from("python-pipeline").ward(&["check"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("dup_a.py:1:1 ward:python/duplicate-code"), "{text}");
    assert!(text.contains("dead.py:1:1 ward:python/unused-function unused function 'dead_helper'"), "{text}");
    // `read_file` opens the path in files.py; the value comes from a request in web.py.
    assert!(text.contains("web.py:10:12 ward:python/path-injection"), "{text}");
    assert!(!text.contains("files.py:"), "{text}");
}

/// The project has Swift type facts and a taint finding with a flow path: the second run of an
/// unchanged project reads every file from the cache and reports the same.
#[test]
fn a_second_run_on_an_unchanged_project_analyses_no_file() {
    let project = Project::from("swift-pipeline");
    let first = project.ward(&["check", "--format", "json", "--timings"]);
    let second = project.ward(&["check", "--format", "json", "--timings"]);
    assert!(stdout(&first).contains("ward:swift/command-injection"), "{}", stdout(&first));
    assert_eq!(normalise(&stdout(&second), &project.0), normalise(&stdout(&first), &project.0));
    let files = |out: &Output| stderr(out).lines().find(|line| line.trim_start().starts_with("files:")).unwrap_or_default().to_owned();
    assert!(files(&first).contains("from the cache") && !files(&first).contains(" 0 analysed"), "{}", files(&first));
    assert!(files(&second).contains("files: 0 analysed"), "{}", stderr(&second));
}

#[test]
fn the_gate_reports_swift_duplicates_taint_and_definitions_that_no_file_or_no_other_module_reads() {
    let out = Project::from("swift-pipeline").ward(&["check", "--format", "json"]);
    let json = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{json}");
    assert!(json.contains("ward:swift/duplicate-code"), "{json}");
    // A TYPES rule runs with the native Swift type facts, not as unavailable.
    assert!(json.contains("ward:swift/typesafe-array-init"), "{json}");
    for expected in [
        "unused function 'helper' is not used in any file",
        "unused function 'reset' is not used in any file",
        "property 'count' is assigned but never read in any file",
        "protocol 'Drawable' is only used to conform to, never as a type",
        "public declaration 'Box' is used only within module 'Core'; it can be internal",
    ] {
        assert!(json.contains(expected), "{expected}: {json}");
    }
    // App reads Shared, so it stays public.
    assert!(!json.contains("'Shared'"), "{json}");
    // A taint rule runs over the Swift control flow.
    assert!(json.contains("ward:swift/command-injection"), "{json}");
}

#[test]
fn a_second_run_reads_the_cache_and_prints_the_same_json() {
    let project = Project::from("python-pipeline");
    let first = project.normalised(&["check", "--format", "json"]);
    assert!(project.0.join(".ward/cache/analysis").is_dir(), "the first run writes the cache");
    let second = project.normalised(&["check", "--format", "json"]);
    assert_eq!(first, second);
    assert!(first.0.contains("ward:python/path-injection"), "{}", first.0);
}

#[test]
fn editing_the_file_a_unit_follows_a_call_into_changes_its_cached_findings() {
    let project = Project::from("python-pipeline");
    assert!(stdout(&project.ward(&["check"])).contains("web.py:10:12 ward:python/path-injection"));
    // The unit web.py is unchanged; its dependency files.py now reduces the path.
    fs::write(
        project.0.join("files.py"),
        "import os\n\n\ndef read_file(path):\n    with open(os.path.basename(path)) as handle:\n        return handle.read()\n",
    )
    .expect("edit files.py");
    let text = stdout(&project.ward(&["check"]));
    assert!(!text.contains("ward:python/path-injection"), "{text}");
}

/// 0.12.x's stderr log: quiet without `--verbose`; with it the stage lines (FINE) but no per-file
/// line (FINER), and stdout stays pure JSON.
#[test]
fn verbose_logs_the_stage_lines_on_stderr_and_a_normal_run_logs_nothing() {
    let project = Project::from("python");
    assert_eq!(stderr(&project.ward(&["check", "--format", "json"])), "");
    let out = project.ward(&["--verbose", "check", "--format", "json"]);
    let err = stderr(&out);
    assert!(err.contains("[FINE] ward_analysis_engine::application::rule::engine: event=cache-run analyzed="), "{err}");
    assert!(!err.contains("[FINER]") && !err.contains("event=cache-miss"), "{err}");
    assert!(stdout(&out).trim_start().starts_with('{') && !stdout(&out).contains("[FINE]"));
}

/// The stages of the `ward` gate that a verbose run times, in the order the run goes through them.
const TIMED_STAGES: [&str; 12] = ["config", "type facts", "discovery", "file filters", "project index", "prepare rules", "unit keys", "rules", "rule run", "project rules", "cache write", "report"];

/// The `(stage, elapsed_ms)` of each `event=stage_timing` line of a log.
fn stage_timings(log: &str) -> Vec<(String, u64)> {
    log.lines()
        .filter_map(|line| line.split_once("event=stage_timing stage=\"").map(|(_, rest)| rest))
        .filter_map(|rest| rest.split_once("\" elapsed_ms="))
        .map(|(stage, ms)| (stage.to_owned(), ms.trim().parse().expect("elapsed_ms is a number")))
        .collect()
}

#[test]
fn a_verbose_run_logs_a_timing_event_for_each_stage_and_a_warm_run_analyses_no_file() {
    let project = distribution_project();
    let args = ["--verbose", "check", "--format", "json", "--max-findings", "0"];
    let cold = project.ward(&args);
    assert!(stage_timings(&stderr(&cold)).len() >= TIMED_STAGES.len(), "{}", stderr(&cold));
    let warm = project.ward(&args);
    let log = stderr(&warm);
    let stages: Vec<String> = stage_timings(&log).into_iter().map(|(stage, _)| stage).collect();
    for wanted in TIMED_STAGES {
        assert!(stages.iter().any(|stage| stage == wanted), "no timing event for `{wanted}`: {stages:?}\n{log}");
    }
    assert!(log.contains("event=ward-gate-cache analyzed=0 cached=2"), "a warm run analyses no file: {log}");
    assert!(serde_json::from_str::<serde_json::Value>(&stdout(&warm)).is_ok(), "stdout stays pure JSON");
    assert!(!stdout(&warm).contains("stage_timing"));
}

#[test]
fn the_architecture_file_reports_its_rule_name_and_reason_as_0_12_x_does() {
    let project = Project::from("python");
    for (path, text) in [
        ("src/main/java/shop/domain/Order.java", "package shop.domain;\n\nimport shop.infrastructure.Db;\n\npublic class Order {}\n"),
        ("src/main/java/shop/infrastructure/Db.java", "package shop.infrastructure;\n\npublic class Db {}\n"),
    ] {
        fs::create_dir_all(project.0.join(path).parent().expect("parent")).expect("dirs");
        fs::write(project.0.join(path), text).expect("write");
    }
    fs::write(project.0.join("ward.toml"), "version = 2\n[checks.ward]\nuses = \"ward\"\n").expect("write");
    fs::write(project.0.join("ward-architecture.toml"), "version = 1\n\n[[rule]]\nname = \"domain-is-pure\"\nselect = { directories = [\"domain\"] }\nmust-not-depend-on = { directories = [\"infrastructure\"] }\nbecause = \"the domain must not know its adapters\"\n").expect("write");
    let (report, code) = project.normalised(&["check", "--format", "json"]);
    assert_eq!(code, 1, "{report}");
    assert!(report.contains("\"rule\": \"ward:architecture/dependencies\"") || report.contains("\"rule\":\"ward:architecture/dependencies\""), "{report}");
    assert!(report.contains("domain-is-pure: src/main/java/shop/domain/Order.java must not depend on src/main/java/shop/infrastructure/Db.java, because the domain must not know its adapters"), "{report}");
    fs::write(project.0.join("ward-architecture.toml"), "version = 2\n").expect("write");
    let (report, code) = project.normalised(&["check", "--gate", "ward"]);
    assert!(report.contains("ward-architecture.toml: version: expected 1, got 2"), "{report}");
    assert_eq!(code, 1);
}

/// `tool` of the JDK found as the product finds it: `JAVA_HOME/bin`, else the `PATH`.
fn jdk_tool(tool: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{tool}.exe") } else { tool.to_owned() };
    let home = std::env::var_os("JAVA_HOME").map(|home| PathBuf::from(home).join("bin").join(&file));
    let on_path = std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|dir| dir.join(&file)).find(|path| path.is_file()));
    home.filter(|path| path.is_file()).or(on_path)
}

/// A Java project written by the test (Java sources must not sit under `crates`).
fn java_classpath_project() -> Project {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("ward-cli-java-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    fs::create_dir_all(dir.join("src")).expect("dirs");
    fs::write(dir.join("src/Use.java"), "class Use {\n  void run(lib.Names names) {\n    names.size();\n  }\n}\n").expect("write");
    fs::write(dir.join("ward.toml"), "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"src/**/*.java\"]\n").expect("write");
    let rules = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"java.rv-return-value-ignored-no-side-effect\"]\n";
    fs::write(dir.join("ward-rules.toml"), rules).expect("write");
    Project(fs::canonicalize(dir).expect("temp dir"))
}

/// A Java project whose `Use` ignores `size()` of `lib.Names`, a class that only a jar holds, and
/// that is the library class built with the JDK's `javac` and `jar`; `None` without those tools.
fn java_project_over_a_library_jar(classpath: bool) -> Option<Project> {
    let (javac, jar) = (jdk_tool("javac")?, jdk_tool("jar")?);
    let project = java_classpath_project();
    let root = &project.0;
    // Outside the project, so its sources are never read as project files.
    let scratch = root.with_file_name(format!("{}-library", root.file_name().expect("name").to_string_lossy()));
    let source = scratch.join("src/lib/Names.java");
    fs::create_dir_all(source.parent().expect("parent")).expect("dirs");
    fs::write(&source, "package lib;\npublic interface Names extends java.util.List<String> {}\n").expect("write");
    let classes = scratch.join("classes");
    fs::create_dir_all(&classes).expect("classes");
    let compiled = Command::new(javac).arg("-d").arg(&classes).arg(&source).output().expect("javac");
    assert!(compiled.status.success(), "{}", stderr(&compiled));
    let packed = Command::new(jar).arg("cf").arg(root.join("lib.jar")).arg("-C").arg(&classes).arg(".").output().expect("jar");
    assert!(packed.status.success(), "{}", stderr(&packed));
    let _ = fs::remove_dir_all(&scratch);
    if classpath {
        let toml = root.join("ward.toml");
        let text = fs::read_to_string(&toml).expect("ward.toml");
        fs::write(&toml, text.replace("uses = \"ward\"\n", "uses = \"ward\"\njava-classpath = \"classpath.txt\"\n")).expect("write");
        fs::write(root.join("classpath.txt"), "lib.jar\n").expect("write");
    }
    Some(project)
}

/// Whether the rule reports the ignored `size()` with certainty, and whether it reports it as `low`.
fn ignored_size_reports(project: &Project) -> (bool, bool) {
    let out = project.ward(&["check", "--gate", "ward", "--format", "json"]);
    let report = stdout(&out);
    assert!(!report.contains("\"status\":\"ERROR\"") && !report.contains("not run") &&!report.contains("execution error"), "{report}{}", stderr(&out));
    let low = report.contains("\"confidence\":\"low\"");
    (report.contains("rv-return-value-ignored-no-side-effect") && !low, low)
}

#[test]
fn a_java_classpath_jar_lets_a_type_rule_see_the_types_of_its_classes() {
    let (Some(without), Some(with)) = (java_project_over_a_library_jar(false), java_project_over_a_library_jar(true)) else {
        eprintln!("SKIPPED: no javac and jar in JAVA_HOME or on the PATH");
        return;
    };
    assert_eq!(ignored_size_reports(&without), (false, false), "without the jar the type of Names is unknown, so the rule reports nothing");
    assert_eq!(ignored_size_reports(&with), (true, false), "with the jar Names is a List, so the ignored size() is reported");
}

#[test]
fn a_turborepo_member_without_a_ward_toml_stops_the_check_like_the_jar() {
    let dir = std::env::temp_dir().join(format!("ward-cli-turbo-{}", std::process::id()));
    fs::create_dir_all(dir.join("apps/api/src/main/java")).expect("dirs");
    fs::write(dir.join("apps/api/pom.xml"), "<project/>").expect("pom");
    fs::write(dir.join("apps/api/src/main/java/A.java"), "class A {}\n").expect("source");
    fs::write(dir.join("package.json"), r#"{"name":"r","private":true,"workspaces":["apps/*"]}"#).expect("package");
    fs::write(dir.join("turbo.json"), r#"{"tasks":{"build":{}}}"#).expect("turbo");
    fs::write(dir.join("apps/api/package.json"), r#"{"name":"api","scripts":{"quality:test":"true"}}"#).expect("member");
    let gate = "[checks.secrets]\nenabled = true\nuses = \"secrets\"\nprofiles = [\"default\"]\n";
    fs::write(dir.join("ward.toml"), format!("version = 2\n{gate}")).expect("root config");
    let run = || Command::new(env!("CARGO_BIN_EXE_ward")).args(["check", "--format", "json"]).current_dir(&dir).output().expect("run");
    let missing = run();
    assert!(stdout(&missing).contains("\"status\":\"ERROR\""), "{}", stdout(&missing));
    // The message names the member's file with the platform separator, doubled in JSON on Windows.
    assert!(["apps/api/ward.toml", r"apps\\api\\ward.toml"].iter().any(|path| stdout(&missing).contains(path)), "{}", stdout(&missing));
    fs::write(dir.join("apps/api/ward.toml"), format!("version = 2\n{gate}")).expect("member config");
    let both = stdout(&run());
    assert!(both.contains("\"apps/api: secrets\""), "{both}");
    assert!(both.contains("rule(s), 0 finding(s)"), "{both}");
    let _ = fs::remove_dir_all(dir);
}

/// A project whose C# rules find 3 `sql-injection` and 7 `field-not-private` findings (#1254).
fn distribution_project() -> Project {
    let project = Project::from("detect/dotnet-sln");
    let write = |path: &str, text: &str| fs::write(project.0.join(path), text).expect("write");
    write("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n");
    write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.sql-injection\", \"csharp.field-not-private\"]\n");
    write("src/A/Orders.cs", &csharp_fixture("sql-injection", "violating.cs"));
    write("src/A/Fields.cs", &csharp_fixture("field-not-private", "violating.cs"));
    project
}

fn ward_check(project: &Project, args: &[&str]) -> serde_json::Value {
    ward_check_exiting(project, args, 1)
}

fn ward_check_exiting(project: &Project, args: &[&str], exit: i32) -> serde_json::Value {
    let mut all = vec!["check", "--format", "json"];
    all.extend(args);
    let out = project.ward(&all);
    assert_eq!(out.status.code(), Some(exit), "{}", stderr(&out));
    let report: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("JSON report");
    report["checks"][0].clone()
}

#[test]
fn the_json_report_counts_the_findings_per_rule_even_when_it_lists_few() {
    let ward = ward_check(&distribution_project(), &["--max-findings", "2"]);
    assert_eq!(ward["findings"].as_array().expect("findings").len(), 2, "{ward}");
    assert_eq!(ward["findingsTotal"], 10, "{ward}");
    let rules: Vec<(String, String, u64)> = ward["ruleSummary"]
        .as_array()
        .expect("ruleSummary")
        .iter()
        .map(|rule| (rule["rule"].as_str().unwrap().to_owned(), rule["category"].as_str().unwrap().to_owned(), rule["count"].as_u64().unwrap()))
        .collect();
    assert_eq!(rules.iter().map(|(rule, _, count)| (rule.as_str(), *count)).collect::<Vec<_>>(), [("ward:csharp/field-not-private", 7), ("ward:csharp/sql-injection", 3)], "{rules:?}");
    assert!(rules.iter().all(|(_, category, _)| !category.is_empty()), "{rules:?}");
}

/// The distribution project with a rule that reports low-certainty findings in a third file.
fn project_with_low_findings() -> Project {
    let project = Project::from("detect/dotnet-sln");
    let write = |path: &str, text: &str| fs::write(project.0.join(path), text).expect("write");
    write("ward.toml", "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n");
    write("ward-rules.toml", "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"csharp.sql-string-formatting\", \"csharp.field-not-private\"]\n");
    write("src/A/Orders.cs", &csharp_fixture("sql-string-formatting", "violating.cs"));
    write("src/A/Fields.cs", &csharp_fixture("field-not-private", "violating.cs"));
    project
}

/// How many findings of `certainty` the check lists.
fn listed(check: &serde_json::Value, certainty: &str) -> u64 {
    check["findings"].as_array().expect("findings").iter().filter(|finding| finding["certainty"] == certainty).count() as u64
}

#[test]
fn every_json_finding_has_a_certainty_and_the_summary_counts_add_up_to_the_list() {
    let check = ward_check_exiting(&project_with_low_findings(), &["--max-findings", "all"], 0);
    let findings = check["findings"].as_array().expect("findings");
    assert!(findings.iter().all(|finding| matches!(finding["certainty"].as_str(), Some("high" | "low"))), "{check}");
    assert_eq!((listed(&check, "high"), listed(&check, "low")), (7, 2), "{check}");
    assert_eq!((check["findingsTotal"].as_u64(), check["findingsLow"].as_u64(), check["findingsTruncated"].as_bool()), (Some(7), Some(2), Some(false)), "{check}");
    let counted = check["findingsTotal"].as_u64().unwrap() - check["findingsHidden"].as_u64().unwrap() + check["findingsLow"].as_u64().unwrap();
    assert_eq!(counted, findings.len() as u64, "{check}");
}

#[test]
fn the_low_findings_stay_listed_and_counted_when_the_limit_cuts_the_others() {
    let check = ward_check_exiting(&project_with_low_findings(), &["--max-findings", "2"], 0);
    assert_eq!((listed(&check, "high"), listed(&check, "low")), (2, 2), "{check}");
    assert_eq!((check["findingsTotal"].as_u64(), check["findingsLow"].as_u64(), check["findingsTruncated"].as_bool()), (Some(7), Some(2), Some(true)), "{check}");
    let left_out = check["findingsTotal"].as_u64().unwrap() - check["findingsHidden"].as_u64().unwrap() - listed(&check, "high");
    assert_eq!(left_out + check["findings"].as_array().expect("findings").len() as u64 - listed(&check, "low"), 7, "{check}");
}

#[test]
fn a_check_without_low_findings_counts_zero_and_marks_every_finding_high() {
    let check = ward_check(&distribution_project(), &["--max-findings", "all"]);
    assert_eq!(check["findingsLow"].as_u64(), Some(0), "{check}");
    assert_eq!(listed(&check, "high"), check["findings"].as_array().expect("findings").len() as u64, "{check}");
}

#[test]
fn the_text_report_lists_the_rules_by_count() {
    let out = distribution_project().ward(&["check", "--max-findings", "2"]);
    let text = stdout(&out);
    let field = text.find("7  ward:csharp/field-not-private").expect(&text);
    assert!(field < text.find("3  ward:csharp/sql-injection").expect(&text), "{text}");
}

#[test]
fn max_findings_all_lists_every_finding() {
    let project = distribution_project();
    let all = ward_check(&project, &["--max-findings", "all"]);
    assert_eq!((all["findings"].as_array().expect("findings").len(), all["findingsTruncated"].as_bool()), (10, Some(false)), "{all}");
}

#[test]
fn rule_lists_only_the_findings_of_the_named_rules_and_may_repeat() {
    let project = distribution_project();
    let one = ward_check(&project, &["--max-findings", "all", "--rule", "ward:csharp/sql-injection"]);
    let rules: Vec<&str> = one["findings"].as_array().expect("findings").iter().map(|f| f["rule"].as_str().unwrap()).collect();
    assert_eq!(rules, ["ward:csharp/sql-injection"; 3], "{one}");
    assert_eq!(one["findingsTotal"], 3, "{one}");
    assert_eq!(one["ruleSummary"].as_array().expect("ruleSummary").len(), 1, "{one}");
    let both = ward_check(&project, &["--max-findings", "all", "--rule", "ward:csharp/sql-injection", "--rule", "ward:csharp/field-not-private"]);
    assert_eq!(both["findingsTotal"], 10, "{both}");
}
