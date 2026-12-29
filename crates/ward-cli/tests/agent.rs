//! Scenarios of #1056 for `ward integrate` and `ward hook`, run through the real binary against
//! what the 0.12.4 binary wrote (`tests/golden/integrate`, each file with `.txt` appended).
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A fresh Git repository with an empty Python project at `project` below it.
struct Repository(PathBuf);

impl Repository {
    fn new(project: &str) -> Repository {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-agent-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let root = if project == "." { dir.clone() } else { dir.join(project) };
        fs::create_dir_all(&root).expect("create");
        fs::create_dir(dir.join(".git")).expect("git dir");
        fs::write(root.join("pyproject.toml"), "").expect("pyproject");
        let canonical = fs::canonicalize(dir).expect("temp dir");
        // Windows canonical paths carry a `\\?\` prefix that Ward's output does not print.
        let plain = canonical.to_str().expect("utf-8").trim_start_matches(r"\\?\").to_owned();
        Repository(PathBuf::from(plain))
    }

    fn ward(&self, args: &[&str], stdin: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ward"))
            .args(args)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run ward");
        std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), stdin.as_bytes()).expect("write stdin");
        child.wait_with_output().expect("wait")
    }

    /// Stdout and the exit code, as the golden files hold them.
    fn transcript(&self, args: &[&str]) -> String {
        let out = self.ward(args, "");
        let text = String::from_utf8(out.stdout).expect("utf-8").replace(self.0.to_str().expect("utf-8"), "<ROOT>").replace("<ROOT>\\", "<ROOT>/");
        format!("{text}exit {}\n", out.status.code().expect("exit code"))
    }

    /// Every file Ward wrote, by path relative to the repository.
    fn written(&self) -> Vec<String> {
        let mut files = Vec::new();
        collect(&self.0, &self.0, &mut files);
        files.retain(|file| !file.ends_with("pyproject.toml"));
        files.sort();
        files
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect(root, &path, files);
        } else {
            files.push(path.strip_prefix(root).expect("below root").to_string_lossy().into_owned());
        }
    }
}

fn golden(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/integrate").join(name)).unwrap_or_else(|e| panic!("golden {name}: {e}"))
}

fn assert_written_like_the_jar(repository: &Repository, case: &str) {
    let expected_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/integrate").join(case);
    let mut expected = Vec::new();
    collect(&expected_dir, &expected_dir, &mut expected);
    let mut expected: Vec<String> = expected.iter().map(|file| file.trim_end_matches(".txt").to_owned()).collect();
    expected.sort();
    assert_eq!(repository.written(), expected, "files of {case}");
    for file in expected {
        assert_eq!(fs::read_to_string(repository.0.join(&file)).expect("written"), golden(&format!("{case}/{file}.txt")), "{case}: {file}");
    }
}

#[test]
fn each_integration_writes_the_files_of_the_jar() {
    for agent in ["claude-code", "codex", "opencode", "amp"] {
        let repository = Repository::new(".");
        assert_eq!(repository.transcript(&["integrate", agent]), golden(&format!("root-{agent}.txt")), "ward integrate {agent}");
        assert_written_like_the_jar(&repository, &format!("root-{agent}"));
        let again = repository.ward(&["integrate", agent], "");
        assert!(String::from_utf8_lossy(&again.stdout).starts_with("ALREADY_PRESENT: "), "{agent} refresh");
        let removed = repository.ward(&["integrate", agent, "--remove"], "");
        assert!(String::from_utf8_lossy(&removed.stdout).starts_with("REMOVED: "), "{agent} removal");
    }
}

#[test]
fn a_nested_project_installs_at_the_repository_root_and_reports_the_prompt_table() {
    let repository = Repository::new("svc");
    assert_eq!(repository.transcript(&["integrate", "claude-code", "-C", "svc", "--prompt-hook"]), golden("nested-claude-code.txt"));
    assert_written_like_the_jar(&repository, "nested-claude-code");
}

#[test]
fn a_user_owned_file_in_the_way_is_kept_and_the_conflict_reported() {
    let repository = Repository::new(".");
    fs::create_dir(repository.0.join(".codex")).expect("dir");
    fs::write(repository.0.join(".codex/hooks.json"), "{\"mine\":true}\n").expect("user file");
    assert_eq!(repository.transcript(&["integrate", "codex"]), golden("conflict-codex.txt"));
    assert_eq!(fs::read_to_string(repository.0.join(".codex/hooks.json")).expect("kept"), "{\"mine\":true}\n");
}

#[test]
fn the_prompt_hook_enables_the_prompt_table_of_the_secrets_check() {
    let repository = Repository::new(".");
    fs::write(repository.0.join("ward.toml"), "version = 2\n\n[checks.secrets]\nuses = \"secrets\"\n").expect("ward.toml");
    let out = repository.ward(&["integrate", "codex", "--prompt-hook"], "");
    assert!(String::from_utf8_lossy(&out.stdout).ends_with("Enabled [checks.secrets.prompts] in ward.toml.\n"));
    assert!(fs::read_to_string(repository.0.join("ward.toml")).expect("toml").ends_with("\n# ward-owned: prompt-hook v1 begin\n[checks.secrets.prompts]\nenabled = true\n# ward-owned: prompt-hook v1 end\n"));
    let amp = repository.ward(&["integrate", "amp", "--prompt-hook"], "");
    assert!(String::from_utf8_lossy(&amp.stdout).ends_with("Prompt hook is not supported for amp; none was installed.\n"));
}

#[test]
fn the_agent_menu_reads_the_choice_from_stdin() {
    let repository = Repository::new(".");
    let chosen = repository.ward(&["integrate"], "3\n");
    let text = String::from_utf8_lossy(&chosen.stdout);
    assert!(text.starts_with("Select an agent integration:\n1) opencode\n") && text.contains("Choose an agent [1-11]: CHANGED: Created Ward codex native hook integration.\n"), "{text}");
    let none = repository.ward(&["integrate"], "");
    assert_eq!((none.status.code(), String::from_utf8_lossy(&none.stderr).into_owned()), (Some(2), "ward: No agent selected. Pass an agent argument or choose one interactively.\n".to_owned()));
}

#[test]
fn hooks_block_a_secret_in_a_prompt_and_let_a_clean_one_through() {
    let repository = Repository::new(".");
    fs::write(repository.0.join("ward.toml"), "version = 2\n\n[checks.secrets]\nuses = \"secrets\"\n\n[checks.secrets.prompts]\nenabled = true\n").expect("ward.toml");
    // The fake token of the secret rule's fixture, read at run time so no secret is in this file.
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/rules/secrets/github-pat/violating.txt");
    let token = fs::read_to_string(fixture).expect("fixture").trim().to_owned();
    let prompt = |event: &str, text: &str| format!("{{\"hook_event_name\":\"{event}\",\"prompt\":\"{text}\"}}");
    let claude = repository.ward(&["hook", "claude-code", "--event-stdin"], &prompt("UserPromptSubmit", &token));
    let reason = String::from_utf8_lossy(&claude.stdout).into_owned();
    assert!(reason.starts_with("{\"decision\":\"block\",\"reason\":\"Ward blocked this prompt: it contains a secret.\\n- ward:secrets/github-pat in the message"), "{reason}");
    assert!(!reason.contains(&token));
    let cursor = repository.ward(&["hook", "native", "--agent", "cursor", "--event-stdin"], &prompt("beforeSubmitPrompt", &token));
    assert!(String::from_utf8_lossy(&cursor.stdout).starts_with("{\"continue\":false,\"user_message\":\"Ward blocked this prompt"));
    let clean = repository.ward(&["hook", "claude-code", "--event-stdin"], &prompt("UserPromptSubmit", "hello"));
    assert_eq!((clean.status.code(), clean.stdout.len()), (Some(0), 0));
}

#[test]
fn hook_usage_errors_print_the_usage_of_the_jar() {
    let repository = Repository::new(".");
    let native = repository.ward(&["hook", "native"], "");
    assert_eq!(native.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&native.stderr).starts_with("Missing required option: '--agent=<agent>'\nUsage: ward hook native [--event-stdin] [--verbose] --agent=<agent> [-C=<dir>]\n"));
    let unknown = repository.ward(&["hook", "native", "--agent", "nope"], "");
    assert_eq!(String::from_utf8_lossy(&unknown.stderr), "Ward native hook could not complete validation: Unsupported native hook agent: nope\n");
    let threshold = repository.ward(&["hook", "claude-code", "--learn-after", "0"], "");
    assert_eq!((threshold.status.code(), String::from_utf8_lossy(&threshold.stderr).into_owned()), (Some(2), "--learn-after must be at least 1\n".to_owned()));
}

/// A project whose `ward` check finds `debugger` statements, with one dense line of code that looks
/// like a bundle and holds one.
fn minified_looking_project() -> Repository {
    let repository = Repository::new(".");
    let checks = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\", \"edit\"]\nrules = [\"ward:javascript/no-debugger\"]\n";
    fs::write(repository.0.join("ward.toml"), checks).expect("ward.toml");
    fs::write(repository.0.join("package.json"), "{\"name\":\"p\",\"version\":\"1.0.0\"}\n").expect("package.json");
    let body: String = (0..300).map(|i| format!("var a{i}=function(e,t){{return this.x(e,t)}};")).collect();
    fs::create_dir(repository.0.join("public")).expect("dist");
    fs::write(repository.0.join("public/app.js"), format!("{body}function g(){{debugger;return 1}}\n")).expect("app.js");
    repository
}

#[test]
fn a_minified_looking_file_nobody_named_is_skipped_and_listed() {
    let repository = minified_looking_project();
    let out = repository.ward(&["check", "--format", "json"], "");
    let json = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(json.contains("\"skippedFiles\":[{\"file\":\"public/app.js\",\"reason\":\"minified\"}]"), "{json}");
    assert!(!json.contains("ward:javascript/no-debugger"), "{json}");
}

#[test]
fn a_hook_event_that_edits_a_minified_looking_file_gets_it_analysed() {
    let repository = minified_looking_project();
    let event = "{\"hook_event_name\":\"PostToolUse\",\"tool_name\":\"Write\",\"tool_input\":{\"file_path\":\"public/app.js\"}}";
    let out = repository.ward(&["hook", "claude-code", "--event-stdin"], event);
    let feedback = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(2), "{feedback}");
    // The finding is the debugger statement of the edited file, the only source of the project.
    assert!(feedback.contains("ward: 1 rule(s), 1 finding(s)") && !feedback.contains("skipped"), "{feedback}");
    assert!(feedback.contains("  public/app.js:1 ward:javascript/no-debugger unexpected debugger statement"), "{feedback}");
}

#[test]
fn the_turn_end_check_analyses_a_minified_looking_file_the_turn_changed() {
    let repository = minified_looking_project();
    fs::remove_dir(repository.0.join(".git")).expect("fake git dir");
    let init = ward_native_gates::infrastructure::process::git_command().args(["init", "-q"]).current_dir(&repository.0).status();
    if !init.is_ok_and(|status| status.success()) {
        return;
    }
    let out = repository.ward(&["hook", "claude-code", "--event-stdin"], "{\"hook_event_name\":\"Stop\"}");
    let response = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(response.trim(), "{\"decision\":\"block\",\"reason\":\"Ward quality findings:\\nward: 1 rule(s), 1 finding(s), 1 file(s) analysed, 0 read from the cache\\n  public/app.js:1 ward:javascript/no-debugger unexpected debugger statement\"}");
}

/// A Python project with one file over the size limit (`ward_cli::domain::oversize`, 1 MiB), whose
/// text is one valid statement per line, and one small file.
fn oversized_project() -> Repository {
    let repository = Repository::new(".");
    let checks = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\", \"edit\"]\nrules = [\"ward:python/print-empty-string\"]\n";
    fs::write(repository.0.join("ward.toml"), checks).expect("ward.toml");
    fs::write(repository.0.join("small.py"), "print(\"\")\n").expect("small.py");
    fs::write(repository.0.join("generated.py"), "print(\"\")\n".repeat(110_000)).expect("generated.py");
    repository
}

#[test]
fn a_source_file_over_the_size_limit_is_listed_with_its_size_and_the_rest_is_analysed() {
    let repository = oversized_project();
    let out = repository.ward(&["check", "--format", "json"], "");
    let json = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(json.contains("\"skippedFiles\":[{\"file\":\"generated.py\",\"reason\":\"too-large\",\"bytes\":1100000,\"limit\":1048576}]"), "{json}");
    assert!(json.contains("\"file\":\"small.py\""), "{json}");
    let text = String::from_utf8_lossy(&repository.ward(&["check"], "").stdout).into_owned();
    assert!(text.contains("generated.py (too-large: 1100000 bytes, over the limit of 1048576 bytes)"), "{text}");
}

#[test]
fn a_source_file_over_the_size_limit_that_path_names_fails_the_gate() {
    let repository = oversized_project();
    let out = repository.ward(&["check", "--gate", "ward", "--path", "generated.py", "--format", "json"], "");
    let json = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_ne!(out.status.code(), Some(0), "{json}");
    assert!(json.contains("EXECUTION_ERROR") && json.contains("generated.py: not analysed: 1100000 bytes, over the limit of 1048576 bytes"), "{json}");
}

#[test]
fn a_hook_event_that_edits_a_file_over_the_size_limit_is_blocked_not_passed() {
    let repository = oversized_project();
    let event = "{\"hook_event_name\":\"PostToolUse\",\"tool_name\":\"Write\",\"tool_input\":{\"file_path\":\"generated.py\"}}";
    let out = repository.ward(&["hook", "claude-code", "--event-stdin"], event);
    let feedback = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(2), "{feedback}");
    assert!(feedback.contains("analysis error"), "{feedback}");
}

/// A Python project with one file under the size limit and over the work limit
/// (`ward_cli::domain::oversize::SYNTAX_BUDGET`: 240 KB of lists, about 1.5 million syntax nodes),
/// and one small file.
fn dense_project() -> Repository {
    let repository = oversized_project();
    fs::remove_file(repository.0.join("generated.py")).expect("remove");
    fs::write(repository.0.join("dense.py"), "x=[1,2]\n".repeat(30_000)).expect("dense.py");
    repository
}

#[test]
fn a_source_file_over_the_work_limit_is_listed_with_the_limit_and_the_rest_is_analysed() {
    let repository = dense_project();
    let json = String::from_utf8_lossy(&repository.ward(&["check", "--format", "json"], "").stdout).into_owned();
    assert!(json.contains("\"skippedFiles\":[{\"file\":\"dense.py\",\"reason\":\"too-complex\",\"limit\":1000000}]"), "{json}");
    assert!(json.contains("\"skippedByReason\":{\"too-complex\":1}") && json.contains("\"file\":\"small.py\""), "{json}");
    let text = String::from_utf8_lossy(&repository.ward(&["check"], "").stdout).into_owned();
    assert!(text.contains("dense.py (too-complex: over the limit of 1000000 syntax nodes)"), "{text}");
}

#[test]
fn a_warm_run_does_not_parse_a_large_file_again_to_measure_it() {
    let repository = dense_project();
    let measured = |out: &std::process::Output| String::from_utf8_lossy(&out.stderr).matches("event=work-measured").count();
    assert_eq!(measured(&repository.ward(&["check", "--verbose"], "")), 1);
    assert_eq!(measured(&repository.ward(&["check", "--verbose"], "")), 0);
}

#[test]
fn a_source_file_over_the_work_limit_that_path_names_fails_the_gate() {
    let repository = dense_project();
    let out = repository.ward(&["check", "--gate", "ward", "--path", "dense.py", "--format", "json"], "");
    let json = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_ne!(out.status.code(), Some(0), "{json}");
    assert!(json.contains("EXECUTION_ERROR") && json.contains("dense.py: not analysed: over the limit of 1000000 syntax nodes"), "{json}");
}

/// Source files under the size limit and over the work limit, by name: one long chain of operators
/// in each language, and for Swift also many short statements and one long list.
const DENSE_SOURCES: [(&str, &str, &str, &str); 11] = [
    ("Chain.java", "class Chain { int x = 0\n", "+ a[1] * b\n", ";}\n"),
    ("Chain.kt", "val x = 0 +\n", "a[1] * b +\n", "0\n"),
    ("chain.py", "x = (0\n", "+ a[1] * b\n", ")\n"),
    ("chain.ts", "const x = 0\n", "+ a[1] * b\n", ";\n"),
    ("chain.js", "const x = 0\n", "+ a[1] * b\n", ";\n"),
    ("Chain.cs", "class Chain { int x = 0\n", "+ a[1] * b\n", ";}\n"),
    ("chain.rs", "const X: i32 = 0\n", "+ a[1] * B\n", ";\n"),
    ("chain.swift", "let x = 0\n", "+ a[1] * b\n", ""),
    ("flat.swift", "", "let y = [1, 2]\n", ""),
    ("list.swift", "let x = [\n", "f(1, g(2)),\n", "0]\n"),
    ("broken.py", "", "x=[1,2]\n", "def (:\n"),
];

#[test]
fn every_dense_source_file_is_listed_as_too_complex_and_fails_the_gate_that_names_it() {
    let repository = Repository::new(".");
    let rules = ["java/file-length", "kotlin/file-length", "python/print-empty-string", "typescript/file-length"];
    let more = ["javascript/file-length", "csharp/file-length", "rust/file-length", "swift/file-length"];
    let ids: Vec<String> = rules.iter().chain(&more).map(|id| format!("\"ward:{id}\"")).collect();
    let checks = format!("version = 2\n\n[checks.ward]\nuses = \"ward\"\nrules = [{}]\n", ids.join(", "));
    fs::write(repository.0.join("ward.toml"), checks).expect("ward.toml");
    for (name, head, body, tail) in DENSE_SOURCES {
        let text = [head, &body.repeat(700_000 / body.len()), tail].concat();
        fs::write(repository.0.join(name), text).expect(name);
    }
    let json = String::from_utf8_lossy(&repository.ward(&["check", "--format", "json"], "").stdout).into_owned();
    for (name, ..) in DENSE_SOURCES {
        assert!(json.contains(&format!("{{\"file\":\"{name}\",\"reason\":\"too-complex\",\"limit\":1000000}}")), "{name}: {json}");
        let out = repository.ward(&["check", "--gate", "ward", "--path", name, "--format", "json"], "");
        let named = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_ne!(out.status.code(), Some(0), "{name}: {named}");
        assert!(named.contains(&format!("{name}: not analysed: over the limit of 1000000 syntax nodes")), "{name}: {named}");
    }
}

/// A JavaScript project with one script that ends in a source map comment, one hand-written script
/// with a single long string, and one plain script.
fn build_output_project() -> Repository {
    let repository = Repository::new(".");
    let checks = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nrules = [\"ward:javascript/no-debugger\"]\n";
    fs::write(repository.0.join("ward.toml"), checks).expect("ward.toml");
    fs::write(repository.0.join("package.json"), "{\"name\":\"p\",\"version\":\"1.0.0\"}\n").expect("package.json");
    fs::write(repository.0.join("built.js"), "function a() {\n  debugger;\n}\n//# sourceMappingURL=built.js.map\n").expect("built.js");
    let long_string = format!("function b() {{\n  return 1;\n}}\nconst LOGO = \"{}\";\n", "QUJD".repeat(2_000));
    fs::write(repository.0.join("hand.js"), long_string).expect("hand.js");
    fs::write(repository.0.join("plain.js"), "function c() {\n  debugger;\n}\n").expect("plain.js");
    repository
}

#[test]
fn the_run_summary_counts_analysed_cached_and_skipped_files_with_the_reason_in_text_and_json() {
    let repository = build_output_project();
    let json = String::from_utf8_lossy(&repository.ward(&["check", "--format", "json"], "").stdout).into_owned();
    assert!(json.contains("\"files\":{\"analysed\":2,\"fromCache\":0,\"skipped\":1,\"skippedByReason\":{\"minified\":1}}"), "{json}");
    assert!(json.contains("\"skippedFiles\":[{\"file\":\"built.js\",\"reason\":\"minified\"}]"), "{json}");
    assert!(json.contains("2 file(s) analysed, 0 read from the cache, 1 skipped (1 minified)"), "{json}");
    // The second run reads the two analysed files from the cache.
    let text = String::from_utf8_lossy(&repository.ward(&["check"], "").stdout).into_owned();
    assert!(text.contains("\nward: 0 file(s) analysed, 2 read from the cache, 1 skipped (1 minified)\n"), "{text}");
    assert!(text.contains("built.js (minified)"), "{text}");
}

#[test]
fn a_script_that_opens_with_a_library_banner_is_skipped_and_counted_like_a_vendored_path() {
    let repository = Repository::new(".");
    let checks = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nrules = [\"ward:javascript/no-debugger\"]\n";
    fs::write(repository.0.join("ward.toml"), checks).expect("ward.toml");
    fs::write(repository.0.join("package.json"), "{\"name\":\"p\",\"version\":\"1.0.0\"}\n").expect("package.json");
    let code = "function a() {\n  debugger;\n}\n";
    fs::write(repository.0.join("fooquery.js"), format!("/*! fooquery v1.2.3 | (c) Someone | MIT license */\n{code}")).expect("banner");
    fs::write(repository.0.join("own.js"), format!("/* Copyright (c) Acme Corp. */\n{code}")).expect("own");
    let json = String::from_utf8_lossy(&repository.ward(&["check", "--format", "json"], "").stdout).into_owned();
    assert!(json.contains("\"skippedFiles\":[{\"file\":\"fooquery.js\",\"reason\":\"vendored\"}]"), "{json}");
    assert!(json.contains("1 file(s) analysed, 0 read from the cache, 1 skipped (1 vendored)"), "{json}");
}
