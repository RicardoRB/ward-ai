//! Gates, tools and options that were removed and must not come back: the `sonar`, `zap` and
//! `enforcer` gate types, detekt and ktlint, and the OpenSpec integration. A project that still
//! wants one of the tools runs it as a plain command check.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_cli::domain::command_type;
use ward_cli::domain::config::ConfigurationReader;
use ward_cli::domain::gate_definitions;
use ward_cli::infrastructure::config::TomlConfigurationReader;

/// Removed gate types and tools, lower case.
const REMOVED_TOOLS: [&str; 5] = ["sonar", "zap", "enforcer", "detekt", "ktlint"];
const REMOVED_CHECK_TYPES: [&str; 6] = ["sonar", "zap", "enforcer", "openspec", "openspec-archived", "openspec-junit-traceability"];

/// A temporary directory, removed when dropped.
struct Directory(PathBuf);

impl Directory {
    fn new(label: &str) -> Directory {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-removed-{label}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create");
        Directory(fs::canonicalize(dir).expect("temp dir"))
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    /// A Git repository with a Cargo package, which init configures without a build tool on PATH.
    fn cargo() -> Directory {
        let dir = Directory::new("cargo");
        assert!(ward_native_gates::infrastructure::process::git_command().args(["init", "-q"]).current_dir(&dir.0).status().expect("git").success());
        dir.write("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        dir.write("src/main.rs", "fn main() {}\n");
        dir
    }

    /// A Git repository with a Maven project and a fake `mvn` in `bin/`.
    fn maven() -> Directory {
        let dir = Directory::new("maven");
        assert!(ward_native_gates::infrastructure::process::git_command().args(["init", "-q"]).current_dir(&dir.0).status().expect("git").success());
        dir.write("pom.xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>com.acme</groupId>\n  <artifactId>app</artifactId>\n  <version>1.0.0</version>\n  <properties>\n    <maven.compiler.release>21</maven.compiler.release>\n  </properties>\n</project>\n");
        dir.write("src/main/java/com/acme/app/App.java", "package com.acme.app;\npublic class App {}\n");
        dir.write("bin/mvn", "#!/bin/sh\necho 'Apache Maven 3.9.11 (x)'\necho 'Java version: 25.0.5, vendor: Eclipse Adoptium'\n");
        executable(&dir.0.join("bin/mvn"));
        dir
    }

    /// `ward <args>` in this directory, with `bin/` first on the path.
    fn ward(&self, args: &[&str]) -> Output {
        let path = format!("{}:{}", self.0.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        Command::new(env!("CARGO_BIN_EXE_ward")).args(args).current_dir(&self.0).env("PATH", path).stdin(Stdio::null()).output().expect("run ward")
    }

    /// The error of reading `ward.toml` with one check whose table body is `body`.
    fn configuration_error(&self, body: &str) -> String {
        self.write("ward.toml", &format!("version = 2\n[checks.x]\n{body}"));
        TomlConfigurationReader.read(&self.0.join("ward.toml")).expect_err("a configuration error").to_string()
    }

    /// The type of the check `x` whose table body is `body`.
    fn check_type(&self, body: &str) -> String {
        self.write("ward.toml", &format!("version = 2\n[checks.x]\n{body}"));
        let configuration = TomlConfigurationReader.read(&self.0.join("ward.toml")).expect("configuration");
        configuration.checks.into_iter().find(|check| check.name == "x").expect("check x").gate_type
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[cfg(not(unix))]
fn executable(_: &Path) {}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every regular file below `tree` whose path is accepted by `keep`, in a stable order. Paths that
/// name Semgrep are never read (clean-room rule of AGENTS.md).
fn files(tree: &Path, keep: &dyn Fn(&str) -> bool, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(tree) else { return };
    let mut paths: Vec<PathBuf> = entries.map(|entry| entry.expect("entry").path()).collect();
    paths.sort();
    for path in paths {
        let name = path.to_string_lossy().replace('\\', "/");
        if name.to_lowercase().contains("semgrep") {
            continue;
        }
        if path.is_dir() {
            files(&path, keep, found);
        } else if keep(&name) {
            found.push(path);
        }
    }
}

/// The production files of every crate: its sources (without test data under `src/test/`) and its
/// resources.
fn production_files() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut crates: Vec<PathBuf> = fs::read_dir(repository_root().join("crates")).expect("crates").map(|entry| entry.expect("entry").path()).filter(|path| path.is_dir()).collect();
    crates.sort();
    for module in crates {
        files(&module.join("src"), &|path| !path.contains("/src/test/"), &mut found);
        files(&module.join("resources"), &|_| true, &mut found);
    }
    assert!(found.len() > 100, "the crates' production files were not found: {}", found.len());
    found
}

/// `path: line` for each line of `files` that `names` accepts and `allowed` does not.
fn violations(files: &[PathBuf], names: &dyn Fn(&str) -> bool, allowed: &dyn Fn(&str, &str) -> bool) -> Vec<String> {
    let root = fs::canonicalize(repository_root()).expect("root");
    let mut found = Vec::new();
    for file in files {
        let relative = fs::canonicalize(file).expect("file").strip_prefix(&root).expect("below root").to_string_lossy().replace('\\', "/");
        let content = text(&fs::read(file).expect("read"));
        // An inline test module is test code, as the Java tests outside `src/main` were.
        let production = if test_only(file) {
            ""
        } else if relative.ends_with(".rs") {
            content.split("#[cfg(test)]").next().unwrap_or_default()
        } else {
            content.as_str()
        };
        for line in production.lines().filter(|line| names(line)) {
            if !allowed(&relative, line.trim()) {
                found.push(format!("{relative}: {}", line.trim()));
            }
        }
    }
    found
}

/// Whether `file` is a module that its parent declares under `#[cfg(test)]`, or one inside a folder
/// module that is.
fn test_only(file: &Path) -> bool {
    let Some(directory) = file.parent() else { return false };
    declared_for_tests(file) || (file.extension().is_some_and(|extension| extension == "rs") && declared_for_tests(directory))
}

/// Whether the parent of `module` (a file or a folder) declares it under `#[cfg(test)]`.
fn declared_for_tests(module: &Path) -> bool {
    let (Some(stem), Some(directory)) = (module.file_stem().and_then(|stem| stem.to_str()), module.parent()) else { return false };
    let declaration = format!("#[cfg(test)]\nmod {stem};");
    (module.is_dir() || module.extension().is_some_and(|extension| extension == "rs"))
        && ["mod.rs", "lib.rs", "main.rs"].iter().any(|parent| fs::read_to_string(directory.join(parent)).is_ok_and(|text| text.replace("\r\n", "\n").contains(&declaration)))
}

fn names_sonar(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("sonarqube") || lower.contains("sonar-maven") || words(&lower).any(|word| word == "sonar")
}

fn names_zap(line: &str) -> bool {
    words(&line.to_lowercase()).any(|word| word == "zap")
}

fn names_kotlin_tool(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("detekt") || lower.contains("ktlint")
}

/// The runs of word characters of `text`, as `\b...\b` sees them.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|word| !word.is_empty())
}

#[test]
fn no_gate_definition_names_a_removed_tool() {
    for id in gate_definitions::ids() {
        let named = format!("{id} {}", gate_definitions::display_name(id)).to_lowercase();
        for removed in REMOVED_TOOLS {
            assert!(!named.contains(removed), "gate {id} names the removed tool {removed}");
        }
    }
    for removed in REMOVED_CHECK_TYPES {
        assert!(!gate_definitions::is_supported(removed), "{removed} is a supported type again");
    }
}

#[test]
fn production_sources_and_resources_do_not_name_sonar_except_the_secrets_rules() {
    let found = violations(&production_files(), &names_sonar, &|path, _| path.contains("/resources/secrets/") || path.contains("/resources/rules/secrets/"));
    assert_eq!(found, Vec::<String>::new(), "production lines that name Sonar");
}

#[test]
fn production_sources_and_resources_do_not_name_zap() {
    assert_eq!(violations(&production_files(), &names_zap, &|_, _| false), Vec::<String>::new(), "production lines that name Zap");
}

#[test]
fn skills_and_user_docs_name_zap_only_on_the_gates_page() {
    let root = repository_root();
    let mut docs = vec![root.join("README.md")];
    let markdown = |path: &str| path.ends_with(".md") || path.ends_with(".mdx");
    files(&root.join("skills"), &markdown, &mut docs);
    files(&root.join("website/src/content/docs"), &|path| markdown(path) && !path.contains("/reference/rules") && !path.ends_with("configuration/gates.mdx"), &mut docs);
    assert_eq!(violations(&docs, &names_zap, &|_, _| false), Vec::<String>::new(), "doc lines that name Zap");
}

#[test]
fn production_code_names_detekt_and_ktlint_only_in_comments_and_kotlin_rule_comments() {
    let allowed = |path: &str, line: &str| {
        // The rule reference names each rule's counterpart in the tools Ward replaced; no gate.
        if path == "crates/ward-cli/src/infrastructure/analysis/rule_reference.rs" {
            return line.starts_with("(\"detekt\", ") || line.starts_with("(\"ktlint\", ");
        }
        // The Kotlin comment checks recognise a project's own `ktlint-disable` / `ktlint-enable` directive comments; no gate.
        if path == "crates/ward-lang-jvm/src/domain/checks/kotlin/linter/comments.rs" && (line.contains("\"/* ktlint-\"") || line.contains("\"ktlint-disable\"")) {
            return true;
        }
        if path.ends_with(".rs") { ["//", "/*", "*"].iter().any(|start| line.starts_with(start)) } else { line.starts_with('#') && path.contains("/rules/kotlin/") }
    };
    assert_eq!(violations(&production_files(), &names_kotlin_tool, &allowed), Vec::<String>::new(), "production lines that name detekt or ktlint");
}

#[test]
fn a_removed_check_type_is_an_unknown_uses_value_that_the_message_does_not_list() {
    let dir = Directory::new("uses");
    for removed in REMOVED_CHECK_TYPES {
        let error = dir.configuration_error(&format!("uses = \"{removed}\"\ncommand = \"tool\"\n"));
        assert!(error.starts_with("'checks.x.uses' must be one of the supported types: [tests, compile,"), "{removed}: {error}");
        let listed = error.split_once('[').map(|(_, list)| list).unwrap_or_default();
        assert!(!listed.to_lowercase().contains(removed.split('-').next().unwrap_or(removed)), "{removed} is listed: {error}");
    }
}

#[test]
fn a_command_that_runs_a_removed_tool_is_a_plain_command_check() {
    let dir = Directory::new("command");
    for command in ["mvn sonar:sonar", "zap-baseline.py -t http://localhost:8080", "./mvnw enforcer:enforce"] {
        assert_eq!(dir.check_type(&format!("command = \"{command}\"\n")), command_type::COMMAND, "{command}");
        let tokens: Vec<String> = command.split_whitespace().map(str::to_owned).collect();
        assert_eq!(command_type::infer(&tokens), command_type::COMMAND, "{command}");
    }
}

/// Clippy was an init gate before #1237; a configuration that still has `[checks.cargo-clippy]` keeps
/// working: it is read as a plain command check, not a configuration error (#1257).
#[test]
fn an_existing_cargo_clippy_check_is_read_and_runs_as_a_plain_command() {
    let dir = Directory::new("clippy");
    dir.write("ward.toml", "version = 2\n[checks.cargo-clippy]\nenabled = true\nprofiles = [\"pre-push\", \"ci\"]\ncommand = \"cargo clippy --workspace --all-targets --all-features -- -D warnings\"\n");
    let configuration = TomlConfigurationReader.read(&dir.0.join("ward.toml")).expect("a configuration with a cargo-clippy check is still valid");
    let check = configuration.checks.into_iter().find(|check| check.name == "cargo-clippy").expect("the check is kept");
    assert_eq!(check.gate_type, command_type::COMMAND);
    assert!(check.enabled);
    assert_eq!(check.command.first().map(String::as_str), Some("cargo"));
    assert!(!gate_definitions::is_supported("cargo-clippy"));
}

#[test]
fn a_leftover_root_key_on_a_check_is_rejected_with_the_key_name() {
    let error = Directory::new("root").configuration_error("command = \"mvn test\"\nroot = \"openspec\"\n");
    assert!(error.contains("'checks.x.root' is no longer supported"), "{error}");
}

#[test]
fn init_rejects_a_removed_gate_like_any_unknown_gate() {
    let dir = Directory::maven();
    for removed in ["sonar", "zap", "enforcer"] {
        let out = dir.ward(&["init", "--dry-run", "--integration", "none", "--gate", removed]);
        let err = text(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{removed}: {err}");
        assert!(err.contains(&format!("Unknown quality gate '{removed}'")), "{removed}: {err}");
    }
    assert!(!dir.0.join("ward.toml").exists());
}

#[test]
fn strict_maven_init_writes_the_native_build_rules_and_no_enforcer_files() {
    let dir = Directory::maven();
    let out = dir.ward(&["init", "--yes", "--preset", "strict", "--integration", "none"]);
    assert_eq!(out.status.code(), Some(0), "{}{}", text(&out.stdout), text(&out.stderr));
    assert!(!fs::read_to_string(dir.0.join("ward.toml")).expect("ward.toml").contains("enforcer"));
    assert!(!dir.0.join("config/enforcer-rules.xml").exists());
    assert!(!fs::read_to_string(dir.0.join("pom.xml")).expect("pom.xml").contains("maven-enforcer-plugin"));
    let rules = fs::read_to_string(dir.0.join("ward-rules.toml")).expect("ward-rules.toml");
    assert!(rules.contains("\"build.dependency-convergence\"") && rules.contains("\"build.require-upper-bound\""), "{rules}");
}

#[test]
fn the_openspec_command_group_and_options_are_usage_errors() {
    let dir = Directory::cargo();
    let cases: [(&[&str], &str); 9] = [
        (&["spec", "validate"], "spec"),
        (&["check", "--exclude-spec"], "--exclude-spec"),
        (&["init", "--integration", "none", "--gate", "secrets", "--tool", "openspec"], "--tool"),
        (&["init", "--integration", "none", "--gate", "secrets", "--openspec-validation", "openspec"], "--openspec-validation"),
        (&["integrate", "claude-code", "--guard-approved-specs"], "guard-approved-specs"),
        (&["integrate", "claude-code", "--no-guard-approved-specs"], "guard-approved-specs"),
        (&["hook", "claude-code", "--exclude-spec"], "--exclude-spec"),
        (&["hook", "claude-code", "--guard-approved-specs"], "--guard-approved-specs"),
        (&["hook", "native", "--agent", "codex", "--guard-approved-specs"], "--guard-approved-specs"),
    ];
    for (args, named) in cases {
        let out = dir.ward(args);
        let err = text(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {err}");
        assert!(err.contains(named), "{args:?}: {err}");
    }
    assert!(!dir.0.join("ward.toml").exists());
    let help = dir.ward(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(!text(&help.stdout).contains(" spec "), "{}", text(&help.stdout));
}
