//! Scenarios of #1056 for `ward init`, run through the real binary with a fake `uv`, `mvn` or
//! `gradle` on the path; the golden files are what 0.12.4 prints and writes for the same projects
//! (`tests/golden/init-*`).
#![forbid(unsafe_code)]
// The fake `uv` is a shell script.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const PYPROJECT: &str = "[project]\nname = \"x\"\nversion = \"0.1.0\"\nrequires-python = \">=3.11\"\n";
const POM: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>com.acme</groupId>\n  <artifactId>app</artifactId>\n  <version>1.0.0</version>\n  <properties>\n    <maven.compiler.release>21</maven.compiler.release>\n  </properties>\n</project>\n";
const GRADLE_KTS: &str = "plugins {\n    java\n}\n\njava {\n    toolchain {\n        languageVersion = JavaLanguageVersion.of(21)\n    }\n}\n";
const MAVEN_VERSION: &str = "#!/bin/sh\necho 'Apache Maven 3.9.11 (x)'\necho 'Java version: 25.0.5, vendor: Eclipse Adoptium'\n";
const GRADLE_VERSION: &str = "#!/bin/sh\nprintf '\\nGradle 9.2.1\\n\\nLauncher JVM:  25.0.5 (Eclipse Adoptium)\\n'\n";

struct Repository(PathBuf);

/// Building a repository on disk, with its fake tools.
impl Repository {
    /// A uv project with the package `x` and its features `billing` and `orders`.
    fn uv(uv_script: &str) -> Repository {
        let repository = Repository::empty();
        repository.write("pyproject.toml", PYPROJECT);
        repository.write("uv.lock", "");
        for file in ["x/__init__.py", "x/billing/__init__.py", "x/orders/__init__.py"] {
            repository.write(file, "");
        }
        repository.executable("uv", uv_script);
        repository
    }

    /// A Java project with the package `com.acme.app`, built by `tool` with the fake `bin/tool`.
    fn jvm(build_file: &str, text: &str, tool: &str, script: &str) -> Repository {
        let repository = Repository::empty();
        repository.write(build_file, text);
        repository.write("src/main/java/com/acme/app/App.java", "package com.acme.app;\npublic class App {}\n");
        repository.executable(tool, script);
        repository
    }

    fn executable(&self, name: &str, script: &str) {
        self.write(&format!("bin/{name}"), script);
        fs::set_permissions(self.0.join("bin").join(name), fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    fn empty() -> Repository {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-init-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&dir).expect("create");
        let repository = Repository(fs::canonicalize(dir).expect("temp dir"));
        assert!(ward_native_gates::infrastructure::process::git_command().args(["init", "-q"]).current_dir(&repository.0).status().expect("git").success());
        repository
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    fn read(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.0.join(file)).ok()
    }
}

/// Running `ward init` in the repository and reading what it printed.
impl Repository {
    /// `ward init` with only `bin/` on the path, after linking the test's `git` into it: no other
    /// tool of the machine (the runner images put the .NET SDK in `/usr/bin`) is found.
    fn init_with_bin_only(&self, args: &[&str]) -> (String, String, Option<i32>) {
        let bin = self.0.join("bin");
        if !bin.join("git").exists() {
            let git = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|directory| directory.join("git")).find(|git| git.is_file()).expect("git on PATH");
            fs::create_dir_all(&bin).expect("bin");
            std::os::unix::fs::symlink(git, bin.join("git")).expect("link git");
        }
        let out: Output = Command::new(env!("CARGO_BIN_EXE_ward")).arg("init").args(args).current_dir(&self.0).env("PATH", bin).stdin(Stdio::null()).output().expect("run");
        self.texts(out)
    }

    fn init(&self, args: &[&str]) -> (String, String, Option<i32>) {
        self.init_with_path(args, &std::env::var("PATH").unwrap_or_default())
    }

    /// `ward init` with `bin/` before `path`.
    fn init_with_path(&self, args: &[&str], path: &str) -> (String, String, Option<i32>) {
        let path = format!("{}:{path}", self.0.join("bin").display());
        let out: Output = Command::new(env!("CARGO_BIN_EXE_ward")).arg("init").args(args).current_dir(&self.0).env("PATH", path).stdin(Stdio::null()).output().expect("run");
        self.texts(out)
    }

    /// `ward init` answering the wizard with the lines of `input`.
    fn init_answering(&self, args: &[&str], input: &str) -> (String, String, Option<i32>) {
        let path = format!("{}:{}", self.0.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        let mut child = Command::new(env!("CARGO_BIN_EXE_ward")).arg("init").args(args).current_dir(&self.0).env("PATH", path).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("run");
        std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), input.as_bytes()).expect("answers");
        self.texts(child.wait_with_output().expect("wait"))
    }

    fn texts(&self, out: Output) -> (String, String, Option<i32>) {
        let root = self.0.display().to_string();
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("utf-8").replace(&root, "ROOT");
        (text(out.stdout), text(out.stderr), out.status.code())
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn golden(name: &str) -> String {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)).expect("golden");
    // 0.14.0 also writes `preset-version`, the release that wrote the file, after the preset.
    if name.ends_with("ward-rules.toml.txt") {
        let version = format!("preset-version = \"{}\"\n", ward_analysis_engine::domain::rule::PresetVersion::current());
        return text.replacen("languages = ", &format!("{version}languages = "), 1);
    }
    text
}

const SUCCEEDS: &str = "#!/bin/sh\nexit 0\n";

#[test]
fn the_strict_preset_writes_the_files_of_0_12_4() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, err, code) = repository.init(&["--preset", "strict", "--integration", "claude-code"]);
    assert_eq!((out.as_str(), err.as_str(), code), (golden("init-uv-strict/stdout.txt").as_str(), "", Some(0)));
    for (file, name) in [("ward.toml", "ward.toml"), ("ward-rules.toml", "ward-rules.toml"), ("mypy.ini", "mypy.ini"), (".coveragerc", "coveragerc"), ("pyproject.toml", "pyproject.toml"), (".gitignore", "gitignore"), (".editorconfig", "editorconfig")] {
        assert_eq!(repository.read(file), Some(golden(&format!("init-uv-strict/{name}.txt"))), "{file}");
    }
    assert!(repository.read(".claude/hooks/ward-edit-write").is_some());
    assert_eq!(repository.init(&["--yes"]), ("Kept existing ward.toml. No changes were made.\n".to_owned(), String::new(), Some(0)));
}

#[test]
fn a_chosen_architecture_writes_its_file_once() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, _, code) = repository.init(&["--yes", "--architecture", "hexagonal"]);
    assert!(out.contains("Wrote Ward section: ROOT/ward-architecture.toml\n") && code == Some(0), "{out}");
    assert_eq!(repository.read("ward-architecture.toml"), Some(golden("init-architecture/hexagonal.toml.txt")));
    repository.write("ward-architecture.toml", "version = 1\n");
    let (out, _, _) = repository.init(&["--yes", "--overwrite", "--architecture", "clean", "--dry-run"]);
    assert!(out.contains("  keep       ward-architecture.toml  (user-owned, not changed)\n"), "{out}");
}

#[test]
fn ci_github_writes_a_workflow_that_installs_this_release() {
    let repository = Repository::uv(SUCCEEDS);
    assert_eq!(repository.init(&["--yes", "--ci", "gitlab"]).1, "ward: Unknown CI provider 'gitlab'. Supported providers: github\n");
    let (out, _, code) = repository.init(&["--yes", "--ci", "github"]);
    assert!(out.contains("Wrote Ward section: ROOT/.github/workflows/ward.yml\n") && code == Some(0), "{out}");
    let workflow = repository.read(".github/workflows/ward.yml").unwrap_or_default();
    assert!(workflow.starts_with("# ward-owned: github-ci v1 begin\nname: Ward\n"), "{workflow}");
    assert!(workflow.contains("        run: uv sync --locked --group ward\n") && workflow.contains(&format!("WARD_VERSION: v{}\n", env!("CARGO_PKG_VERSION"))), "{workflow}");
}

#[test]
fn agent_rules_write_the_limits_of_the_gates_into_agents_md() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, _, code) = repository.init(&["--preset", "strict", "--agent-rules"]);
    assert!(out.contains("Wrote Ward section: ROOT/AGENTS.md\n") && code == Some(0), "{out}");
    let rules = repository.read("AGENTS.md").unwrap_or_default();
    assert!(rules.starts_with("<!-- ward-owned: agent-rules v1 begin -->\n## Ward quality gates\n\n`ward.toml` defines the checks: `mypy`, "), "{rules}");
    assert!(rules.contains("coverage minimum in `ward.toml`; do not lower it.\n") && rules.ends_with("<!-- ward-owned: agent-rules v1 end -->\n"), "{rules}");
}

#[test]
fn quality_hooks_install_on_a_configured_project_and_remove_only_their_section() {
    let repository = Repository::uv(SUCCEEDS);
    repository.write("ward.toml", "version = 2\n");
    assert_eq!(repository.init(&["--quality-hooks", "--dry-run"]).0, "  create     .git/hooks/pre-commit\n               Ward pre-commit section\n  create     .git/hooks/pre-push\n               Ward pre-push section\n");
    assert_eq!(repository.init(&["--quality-hooks"]), ("Installed Ward quality hooks.\n  ROOT/.git/hooks/pre-commit\n  ROOT/.git/hooks/pre-push\n".to_owned(), String::new(), Some(0)));
    let hook = repository.read(".git/hooks/pre-commit").unwrap_or_default();
    assert!(hook.starts_with("# ward-owned: quality-hooks v1 begin\nif ! (\n") && hook.contains("ward check --profile pre-commit \"$@\""), "{hook}");
    repository.write(".git/hooks/pre-push", &format!("{}echo mine\n", repository.read(".git/hooks/pre-push").unwrap_or_default()));
    assert_eq!(repository.init(&["--remove-quality-hooks"]).0, "Removed Ward quality hooks.\n");
    assert_eq!((repository.read(".git/hooks/pre-commit"), repository.read(".git/hooks/pre-push").as_deref()), (None, Some("echo mine\n")));
    let (out, _, code) = repository.init(&["--shared-hooks", "--yes"]);
    assert_eq!((out.as_str(), code), ("Installed Ward quality hooks.\n  ROOT/.githooks/pre-commit\n  ROOT/.githooks/pre-push\n  core.hooksPath\nTeammates run once after cloning: git config core.hooksPath .githooks\n", Some(0)));
    assert_eq!(repository.init(&["--shared-hooks", ".git/x"]).1, "ward: The shared hooks folder must be a repository-relative folder outside .git: .git/x\n");
}

#[test]
fn a_pip_project_without_a_venv_gets_its_files_and_the_next_step_when_python_is_missing() {
    let repository = Repository::empty();
    repository.write("requirements.txt", "requests==2.32.0\n");
    let (out, err, code) = repository.init_with_bin_only(&["--yes"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("Warning: Could not create .venv, so the tools are not installed. Run `python3 -m venv .venv`, then `.venv/bin/python -m pip install -r requirements-ward.txt` yourself."), "{out}");
    assert!(repository.read("ward.toml").is_some() && repository.read("requirements-ward.txt").is_some());
}

#[test]
fn a_failed_install_restores_every_file() {
    let repository = Repository::uv("#!/bin/sh\necho 'error: one' >&2\necho 'error: two' >&2\nexit 3\n");
    let (out, err, code) = repository.init(&["--yes"]);
    assert_eq!(code, Some(2));
    assert!(out.starts_with("Selected quality gate 'mypy': AVAILABLE\n"), "{out}");
    assert_eq!(err, "[WARNING] dev.ward.application.init.InitService: event=initialization-rollback status=applied\nward: `uv sync --group ward` failed with exit code 3; the files init changed were restored.\nerror: one\nerror: two\n");
    assert_eq!(repository.read("pyproject.toml").as_deref(), Some(PYPROJECT));
    for file in ["ward.toml", "ward-rules.toml", "mypy.ini", ".gitignore", ".editorconfig"] {
        assert_eq!(repository.read(file), None, "{file}");
    }
}

#[test]
fn without_a_selection_the_wizard_ends_at_once() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, err, code) = repository.init(&[]);
    assert_eq!(out, "Step 1 of 4\nSelect quality preset: 1) standard  2) strict  3) custom\nChoose a preset [1-3, Enter=1]: ");
    assert_eq!((err.as_str(), code), ("ward: Input ended before the gate selection. In non-interactive mode pass --preset or --gate, or --yes to accept defaults.\n", Some(2)));
    assert_eq!(repository.init(&["--integration", "claude-code"]).1, "ward: No gate selection given. In non-interactive mode pass --preset or --gate, or --yes to accept defaults.\n");
}

#[test]
fn the_wizard_reads_its_answers_line_by_line() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, err, code) = repository.init_answering(&[], "3\n3\n1 5\nn\n");
    assert_eq!((err.as_str(), code), ("", Some(0)), "{out}");
    assert!(out.contains("> [ ] 5) secrets - Detects committed secrets with Ward's native secret rules (no install needed).\n"), "{out}");
    assert!(out.contains("Step 4 of 4\nInstall Ward pre-commit and pre-push quality hooks? [y/N]: Selected quality gate 'mypy': AVAILABLE\n"), "{out}");
    let toml = repository.read("ward.toml").expect("ward.toml");
    assert!(toml.contains("[checks.mypy]") && toml.contains("[checks.secrets]") && !toml.contains("[checks.pytest]"), "{toml}");
    assert!(repository.read(".claude/settings.json").is_some());
    let (kept, _, _) = repository.init_answering(&[], "n\n");
    assert_eq!(kept, "ROOT/ward.toml already exists. Overwrite it? [y/N]: Kept existing ward.toml. No changes were made.\n");
    let (prefilled, _, _) = repository.init_answering(&["--dry-run"], "y\n3\n1\n");
    assert!(prefilled.contains("> [x] 1) mypy") && prefilled.contains("> [ ] 2) pytest"), "{prefilled}");
    assert_eq!(Repository::uv(SUCCEEDS).init_answering(&[], "9\n").1, "ward: Invalid preset selection. Choose 1, 2, or 3.\n");
}

#[test]
fn wrong_options_name_the_supported_values() {
    let repository = Repository::uv(SUCCEEDS);
    assert_eq!(repository.init(&["--preset", "none"]).1, "ward: Unknown preset 'none'. Supported presets: standard, strict, agent\n");
    assert_eq!(repository.init(&["--yes", "--architecture", "onion"]).1, "ward: Unknown architecture 'onion'. Supported architectures: layered, hexagonal, clean\n");
    let (out, err, code) = repository.init(&["--yes", "--integration", "none,claude-code"]);
    assert!(out.ends_with("Selected quality gate 'coverage': AVAILABLE\n"));
    assert_eq!((err.as_str(), code), ("ward: The no-integration choice cannot be combined with another integration.\n", Some(2)));
    assert_eq!(repository.init(&["--yes", "--gate", "ward"]).1, "ward: Quality gate 'ward' comes with a preset: use --preset standard, strict or agent instead of --gate ward.\n");
    let (_, err, code) = repository.init(&["--yes", "--dry-run", "--preset", "standard", "--gate", "ward,ward-format"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(repository.init(&["--gate", "jest"]).1.starts_with("ward: Unknown quality gate 'jest'. Supported gates: [tests, compile, "));
    assert_eq!(repository.read("ward.toml"), None);
}

#[test]
fn the_crap_gate_follows_the_gate_that_writes_its_coverage_data() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, err, code) = repository.init(&["--yes", "--gate", "coverage", "--gate", "crap", "--gate", "mypy"]);
    assert_eq!((out.as_str(), err.as_str(), code), ("Selected quality gate 'coverage': AVAILABLE\nSelected quality gate 'crap': AVAILABLE\nSelected quality gate 'mypy': AVAILABLE\n", "ward: The crap gate needs the 'pytest' gate, which produces its coverage data. Select both gates.\n", Some(2)));
    assert_eq!(repository.init(&["--yes", "--gate", "pytest", "--gate", "crap", "--gate", "coverage"]).2, Some(0));
    let configuration = repository.read("ward.toml").unwrap_or_default();
    let order: Vec<&str> = configuration.lines().filter(|line| line.starts_with("[checks.")).collect();
    assert_eq!(order[..3], ["[checks.pytest]", "[checks.coverage]", "[checks.crap]"]);
    assert!(configuration.contains("[checks.crap]\nenabled = true\nprofiles = [\"pre-push\", \"ci\"]\nuses = \"crap\"\nreport = \".ward/reports/coverage.lcov\"\n"), "{configuration}");
}

#[test]
fn projects_below_the_start_are_discovered_or_named_with_project() {
    let repository = Repository::empty();
    repository.executable("uv", SUCCEEDS);
    for name in ["work/svc", "work/api"] {
        repository.write(&format!("{name}/pyproject.toml"), PYPROJECT);
        repository.write(&format!("{name}/uv.lock"), "");
    }
    let several = "ward: Found several projects. Choose them with --project: --project api --project svc. No files were changed.\n";
    assert_eq!(repository.init(&["-C", "work", "--yes"]).1, several);
    assert_eq!(repository.init(&["-C", "work", "--yes", "--project", "svc/x"]).1, "ward: 'svc/x' is inside the project 'svc'; use --project svc.\n");
    assert_eq!(repository.init(&["-C", "work", "--yes", "--project", "nope"]).1, "ward: 'nope' is not inside a project that Ward init supports.\n");
    let (out, _, code) = repository.init(&["-C", "work", "--yes", "--dry-run", "--project", "svc", "--project", "api", "--integration", "claude-code"]);
    assert_eq!(code, Some(0));
    assert!(out.starts_with("Project ROOT/work/svc:\nSelected quality gate 'mypy': AVAILABLE\n"), "{out}");
    assert!(out.contains("\nProject svc:\n  create     ward.toml\n") && out.contains("\nProject api:\n"), "{out}");
    assert!(out.ends_with("\nRepository root:\n  create     .claude/settings.json\n  create     .claude/hooks/ward-edit-write-work-svc\n  create     .claude/hooks/ward-edit-write-work-api\n\n"), "{out}");
    fs::remove_dir_all(repository.0.join("work/api")).expect("remove");
    let (out, _, code) = repository.init(&["-C", "work", "--yes"]);
    assert_eq!((code, out.starts_with("Discovered project svc.\n")), (Some(0), true), "{out}");
    assert_eq!(Repository::empty().init(&["--yes"]).1, "ward: No supported project detected in ROOT.\n");
}

#[test]
fn a_strict_maven_project_gets_the_pom_of_0_12_4() {
    let repository = Repository::jvm("pom.xml", POM, "mvn", MAVEN_VERSION);
    let (out, err, code) = repository.init(&["--preset", "strict"]);
    let expected = "Selected quality gate 'compile': AVAILABLE\nSelected quality gate 'tests': AVAILABLE\nSelected quality gate 'coverage': AVAILABLE\nSelected quality gate 'build-policy': AVAILABLE\nSelected quality gate 'mutation': AVAILABLE\nCreated ROOT/ward.toml\nUpdated pom.xml with Maven tools:\n- jacoco-maven-plugin 0.8.13\n- pitest-maven 1.30.1\nWrote Ward section: ROOT/.gitignore\nWrote Ward section: ROOT/.editorconfig\nNo agent integration installed.\n";
    assert_eq!((out.as_str(), err.as_str(), code), (expected, "", Some(0)));
    for file in ["ward.toml", "ward-rules.toml", "pom.xml"] {
        assert_eq!(repository.read(file), Some(golden(&format!("init-maven-strict/{file}.txt"))), "{file}");
    }
    assert_eq!(repository.read(".gitignore").as_deref(), Some("# ward-owned: gitignore v1 begin\n.ward/cache/\n# ward-owned: gitignore v1 end\n"));
}

const LAYERS_TABLE: &str = "[[checks.ward.layers]]\nfrom = [\"controller\"]\nforbidden = [\"repository\"]\n";

#[test]
fn a_python_only_project_lists_only_python_and_gets_no_layers_table() {
    let repository = Repository::uv(SUCCEEDS);
    let (out, _, code) = repository.init(&["--yes"]);
    assert_eq!(code, Some(0), "{out}");
    let rules = repository.read("ward-rules.toml").expect("ward-rules.toml");
    assert!(rules.contains("languages = [\"python\"]\n"), "{rules}");
    assert!(!repository.read("ward.toml").expect("ward.toml").contains("[[checks.ward.layers]]"));
    assert!(out.contains("No layers table was written"), "{out}");
}

#[test]
fn a_java_only_project_lists_java_and_keeps_the_controller_repository_layers() {
    let repository = Repository::jvm("pom.xml", POM, "mvn", MAVEN_VERSION);
    let (out, _, code) = repository.init(&["--yes"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(repository.read("ward-rules.toml").expect("ward-rules.toml").contains("languages = [\"java\"]\n"));
    assert!(repository.read("ward.toml").expect("ward.toml").contains(LAYERS_TABLE));
    assert!(!out.contains("No layers table"), "{out}");
}

#[test]
fn a_kotlin_dsl_gradle_build_gets_the_blocks_of_0_12_4() {
    let repository = Repository::jvm("build.gradle.kts", GRADLE_KTS, "gradle", GRADLE_VERSION);
    repository.write("settings.gradle.kts", "rootProject.name = \"app\"\n");
    let (out, _, code) = repository.init(&["--preset", "strict", "--dry-run"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("  modify     build.gradle.kts\n               + jacoco\n               + info.solidsoft.pitest 1.19.0\n               + jacoco-coverage-data\n               + jacoco-xml-report\n               + pitest-junit5\n"), "{out}");
    let (out, err, code) = repository.init(&["--preset", "strict"]);
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert!(out.contains("Updated the Gradle build with tools:\n- jacoco\n- info.solidsoft.pitest\n- jacoco-coverage-data\n- jacoco-xml-report\n- pitest-junit5\n"), "{out}");
    assert_eq!(repository.read("build.gradle.kts"), Some(golden("init-gradle-kts-strict/build.gradle.kts.txt")));
    assert_eq!(repository.read("ward.toml"), Some(golden("init-gradle-kts-strict/ward.toml.txt")));
}

#[test]
fn the_toolchain_decides_which_jvm_gates_init_can_place() {
    let old_gradle = Repository::jvm("build.gradle", "plugins {\n    id 'java'\n}\n", "gradle", "#!/bin/sh\nprintf 'Gradle 8.3\\nLauncher JVM:  21.0.2 (x)\\n'\n");
    let (out, _, code) = old_gradle.init(&["--preset", "strict", "--dry-run"]);
    assert_eq!(code, Some(0));
    assert!(!out.contains("'mutation'"), "{out}");
    assert!(out.contains("  create     ward.toml\n               mutation omitted: info.solidsoft.pitest needs build tool version 8.4+ on JDK 21; this project uses 8.3\n"), "{out}");
    assert_eq!(old_gradle.init(&["--gate", "mutation"]).1, "ward: Quality gate 'mutation' cannot run on this project's JDK: info.solidsoft.pitest needs build tool version 8.4+ on JDK 21; this project uses 8.3.\n");
    let without_maven = Repository::jvm("pom.xml", POM, "git", "#!/bin/sh\nexec /usr/bin/git \"$@\"\n");
    let (out, err, code) = without_maven.init_with_path(&["--yes"], "/nonexistent");
    assert!(out.starts_with("Selected quality gate 'compile': UNAVAILABLE - Maven is unavailable; install Maven or add a Maven Wrapper before running this gate.\n"), "{out}");
    assert_eq!((err.lines().last(), code), (Some("ward: Build tool version could not be determined; install Maven or Gradle, or provide a wrapper."), Some(2)));
    assert!(err.starts_with("[WARNING] dev.ward.infrastructure.process.ProcessCommandExecutor: event=process-failure executable=mvn category=start-failure\n"), "{err}");
}

#[test]
fn a_cargo_workspace_gets_the_gates_and_cycle_roots_of_0_12_4() {
    let repository = Repository::empty();
    repository.write("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\nmembers = [\"crates/*\"]\n");
    repository.write("src/main.rs", "fn main() {}\n");
    repository.write("crates/core/Cargo.toml", "[package]\nname = \"core\"\nversion = \"0.1.0\"\n");
    repository.write("crates/core/src/lib.rs", "\n");
    for tool in ["cargo", "cargo-llvm-cov"] {
        repository.executable(tool, SUCCEEDS);
    }
    let (out, err, code) = repository.init_with_path(&["--preset", "strict"], "/usr/bin:/bin");
    let expected = "Selected quality gate 'cargo-test': AVAILABLE\nSelected quality gate 'coverage': AVAILABLE\nSelected quality gate 'cargo-mutants': UNAVAILABLE - cargo-mutants is not on PATH; run `cargo install --locked cargo-mutants`.\nCreated ROOT/ward.toml\nWarning: The coverage tool of this project measures no branches (Bun), so the coverage check has a line minimum and no minimum-branches.\nWrote Ward section: ROOT/.gitignore\nWrote Ward section: ROOT/.editorconfig\nNo agent integration installed.\n";
    assert_eq!((out.as_str(), err.as_str(), code), (expected, "", Some(0)));
    assert_eq!(repository.read("ward.toml"), Some(golden("init-cargo-strict/ward.toml.txt").replace("roots = [\"src\"]", "roots = [\"src\", \"crates/core/src\"]")));
    assert_eq!(repository.read(".gitignore").as_deref(), Some("# ward-owned: gitignore v1 begin\n.ward/reports/\nmutants.out/\nmutants.out.old/\n.ward/cache/\n# ward-owned: gitignore v1 end\n"));
    assert_eq!(repository.init(&["--preset", "agent", "--overwrite"]).1, "ward: agent is not available yet for Cargo projects; it supports Java, Kotlin, TypeScript, JavaScript, Python and Swift projects; use --preset standard.\n");
}

#[test]
fn a_strict_dotnet_project_pins_stryker_in_a_tool_manifest() {
    let repository = Repository::empty();
    repository.write("App.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n");
    repository.write("A.cs", "class A {}\n");
    let (out, _, code) = repository.init_with_bin_only(&["--preset", "strict", "--dry-run"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("  create     .config/dotnet-tools.json\n               pin dotnet-stryker for the stryker-net gate\n"), "{out}");
    let (out, err, code) = repository.init_with_bin_only(&["--preset", "strict"]);
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert!(out.starts_with("Selected quality gate 'dotnet-build': UNAVAILABLE - dotnet is unavailable; install the .NET SDK from https://dotnet.microsoft.com/download before running this gate.\n"), "{out}");
    assert!(out.contains("Updated .config/dotnet-tools.json with .NET tools:\n- dotnet-stryker\n"), "{out}");
    assert_eq!(repository.read("ward.toml"), Some(golden("init-dotnet-strict/ward.toml.txt")));
    assert_eq!(repository.read(".config/dotnet-tools.json"), Some(golden("init-dotnet-strict/dotnet-tools.json.txt")));
}

#[test]
fn a_tracked_openapi_spec_adds_the_openapi_gates_of_the_preset() {
    let repository = Repository::uv(SUCCEEDS);
    repository.write("openapi.yaml", "openapi: 3.0.3\ninfo:\n  title: x\n  version: 1.0.0\npaths: {}\n");
    assert!(ward_native_gates::infrastructure::process::git_command().args(["add", "openapi.yaml"]).current_dir(&repository.0).status().expect("git").success());
    let (_, err, code) = repository.init(&["--preset", "strict"]);
    assert_eq!((err.as_str(), code), ("", Some(0)));
    let configuration = repository.read("ward.toml").expect("ward.toml");
    assert!(configuration.contains("[checks.openapi-lint]\nenabled = true\nprofiles = [\"default\", \"pre-commit\", \"pre-push\", \"ci\", \"edit\"]\nuses = \"openapi-lint\"\nspec = \"openapi.yaml\"\n\n[checks.openapi-lint.paths]\nmatch = [\"openapi.yaml\"]\n"), "{configuration}");
    assert!(configuration.contains("uses = \"openapi-compat\"\nspec = \"openapi.yaml\"\nbase = \"origin/main\"\n"), "{configuration}");
    let fastapi = Repository::uv(SUCCEEDS);
    fastapi.write("pyproject.toml", &PYPROJECT.replace("requires-python", "dependencies = [\"fastapi\"]\nrequires-python"));
    fastapi.write("app/main.py", "from fastapi import FastAPI\napi = FastAPI()\n");
    assert_eq!(fastapi.init(&["--gate", "openapi-diff"]).1, "ward: openapi-diff checks a committed OpenAPI spec, so it is offered only when Git tracks openapi.yml, openapi.yaml, or openapi.json in src/main/resources or the project root. For a FastAPI app, export its document to openapi.json with: python -c \"import json; from app.main import api; print(json.dumps(api.openapi()))\" > openapi.json\n");
}

#[cfg(target_os = "macos")]
const XCODEBUILD: &str = "#!/bin/sh\nif [ \"$1\" = \"-version\" ]; then echo \"Xcode $XCODE_VERSION\"; echo 'Build version 17B1'; exit 0; fi\nexit 1\n";

#[cfg(target_os = "macos")]
fn swift_package() -> Repository {
    let repository = Repository::empty();
    repository.write("Package.swift", "// swift-tools-version:5.9\nimport PackageDescription\nlet package = Package(name: \"App\", targets: [.target(name: \"App\"), .testTarget(name: \"AppTests\", dependencies: [\"App\"])])\n");
    repository.write("Sources/App/A.swift", "struct A {}\n");
    repository.write("Tests/AppTests/T.swift", "import XCTest\n");
    repository.write(".swiftlint.yml", "# managed-by: ward\nx: 1\n");
    repository.write(".ward/swift-tools/Package.swift", "// managed-by: ward\n");
    repository.write(".ward/swiftlint-strict.yml", "user\n");
    repository.write("bin/xcodebuild-version", "26.1\n");
    repository.executable("xcodebuild", &XCODEBUILD.replace("$XCODE_VERSION", "$(cat \"$(dirname \"$0\")/xcodebuild-version\")"));
    repository.executable("swift", SUCCEEDS);
    repository
}

#[cfg(target_os = "macos")]
#[test]
fn a_swift_package_retires_the_swiftlint_files_of_earlier_versions() {
    let repository = swift_package();
    let (out, err, code) = repository.init_with_path(&["--preset", "strict"], "/usr/bin:/bin");
    let expected = "Selected quality gate 'swift-build': AVAILABLE\nSelected quality gate 'swift-test': AVAILABLE\nSelected quality gate 'swift-coverage': AVAILABLE\nCreated ROOT/ward.toml\nPreserved user-owned rule file: ROOT/.ward/swiftlint-strict.yml\nWarning: No layers table was written: init knows no conventional layer folders for this project, so it names none. Add [[checks.ward.layers]] to ward.toml with your own folders, or rules in ward-architecture.toml.\nWrote Ward section: ROOT/.gitignore\nWrote Ward section: ROOT/.editorconfig\nNo agent integration installed.\n";
    assert_eq!((out.as_str(), err.as_str(), code), (expected, "", Some(0)));
    assert!(!repository.0.join(".swiftlint.yml").exists());
    assert!(!repository.0.join(".ward/swift-tools").exists());
    assert_eq!(repository.read(".ward/swiftlint-strict.yml").as_deref(), Some("user\n"));
    assert_eq!(repository.read("ward.toml"), Some(golden("init-swiftpm-strict/ward.toml.txt")));
}

#[cfg(target_os = "macos")]
#[test]
fn an_old_xcode_stops_swift_init_before_it_writes() {
    let repository = swift_package();
    repository.write("bin/xcodebuild-version", "16.4\n");
    let (out, err, code) = repository.init_with_path(&["--preset", "strict"], "/usr/bin:/bin");
    assert!(out.contains("  conflict   Package.swift  (user-owned, blocks initialization)\n               Xcode 16.4 is INCOMPATIBLE; Ward needs Xcode 26.0 or newer.\n"), "{out}");
    assert_eq!((err.as_str(), code), ("ward: Cannot initialize ROOT: the selected changes conflict with user-owned content (Xcode 16.4 is INCOMPATIBLE; Ward needs Xcode 26.0 or newer.). No files were changed.\n", Some(2)));
    assert!(repository.read("ward.toml").is_none());
    assert!(repository.0.join(".swiftlint.yml").exists());
}

#[test]
fn a_strict_typescript_package_gets_its_dev_dependencies_and_configs() {
    let repository = Repository::empty();
    repository.write("package.json", "{\n  \"name\": \"app\",\n  \"devDependencies\": {\n    \"typescript\": \"^5.9.3\"\n  }\n}\n");
    repository.write("tsconfig.json", "{}\n");
    repository.write("src/a.ts", "export const a = 1;\n");
    repository.executable("npm", "#!/bin/sh\necho \"$@\" >> calls.log\nexit 0\n");
    let (out, err, code) = repository.init_with_path(&["--preset", "strict"], "/usr/bin:/bin");
    let expected = "Selected quality gate 'tsc': AVAILABLE\nSelected quality gate 'vitest': AVAILABLE\nSelected quality gate 'coverage': AVAILABLE\nSelected quality gate 'stryker': AVAILABLE\nCreated ROOT/ward.toml\nUpdated package.json with dev dependencies:\n- vitest\n- @vitest/coverage-v8\n- @stryker-mutator/core\n- @stryker-mutator/vitest-runner\nWarning: No layers table was written: init knows no conventional layer folders for this project, so it names none. Add [[checks.ward.layers]] to ward.toml with your own folders, or rules in ward-architecture.toml.\nWrote Ward section: ROOT/.gitignore\nWrote Ward section: ROOT/.editorconfig\nNo agent integration installed.\n";
    assert_eq!((out.as_str(), err.as_str(), code), (expected, "", Some(0)));
    assert_eq!(repository.read("calls.log").as_deref(), Some("install\n"));
    assert_eq!(repository.read("package.json").as_deref(), Some("{\n  \"name\": \"app\",\n  \"devDependencies\": {\n    \"typescript\": \"^5.9.3\",\n    \"vitest\": \"4.0.18\",\n    \"@vitest/coverage-v8\": \"4.0.18\",\n    \"@stryker-mutator/core\": \"10.2.0\",\n    \"@stryker-mutator/vitest-runner\": \"10.2.0\"\n  }\n}\n"));
    for file in ["ward.toml", "stryker.config.mjs", "vitest.config.mjs"] {
        assert_eq!(repository.read(file), Some(golden(&format!("init-npm-strict/{file}.txt"))), "{file}");
    }
}

#[test]
fn a_turborepo_workspace_gets_member_scripts_and_root_tasks() {
    let repository = Repository::empty();
    repository.write("package.json", "{\n  \"name\": \"mono\",\n  \"private\": true,\n  \"workspaces\": [\"apps/*\", \"packages/*\"],\n  \"devDependencies\": {\n    \"typescript\": \"^5.9.3\"\n  }\n}\n");
    repository.write("turbo.json", "{\n  \"$schema\": \"https://turbo.build/schema.json\",\n  \"tasks\": {\n    \"build\": {}\n  }\n}\n");
    let web = "{\n  \"name\": \"web\",\n  \"scripts\": {\n    \"test\": \"vitest\"\n  },\n  \"devDependencies\": {\n    \"vitest\": \"^4.0.0\"\n  }\n}\n";
    repository.write("apps/web/package.json", web);
    repository.write("packages/core/package.json", "{\n  \"name\": \"core\"\n}\n");
    repository.write("apps/flat/package.json", "{\n  \"name\": \"flat\"\n}\n");
    repository.write("apps/flat/f.ts", "export const f = 1;\n");
    for member in ["apps/web", "packages/core"] {
        repository.write(&format!("{member}/tsconfig.json"), "{}\n");
        repository.write(&format!("{member}/src/a.ts"), "export const a = 1;\n");
    }
    repository.executable("npm", "#!/bin/sh\necho \"$@\" >> calls.log\nexit 0\n");
    let (out, err, code) = repository.init_with_path(&["--preset", "strict"], "/usr/bin:/bin");
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert!(out.contains("These member scripts already run a different command:\n  web test: vitest -> vitest run --coverage\nReplace them? [y/n]: Created ROOT/ward.toml\nUpdated package.json with dev dependencies:\n- turbo\n"), "{out}");
    assert!(out.contains("Warning: web keeps its test script\n"), "{out}");
    assert_eq!(repository.read("calls.log").as_deref(), Some("install\n"));
    assert!(repository.read("apps/web/package.json").is_some_and(|text| text.contains("\"test\": \"vitest\",\n    \"mutation\": \"stryker run\"")));
    assert!(repository.read("apps/flat/ward-rules.toml").is_none() && repository.read("apps/web/stryker.config.mjs").is_some());
    for (file, golden_file) in [("ward.toml", "ward.toml"), ("turbo.json", "turbo.json"), ("packages/core/package.json", "core-package.json")] {
        assert_eq!(repository.read(file), Some(golden(&format!("init-turbo-strict/{golden_file}.txt"))), "{file}");
    }
}

#[test]
fn a_failed_npm_install_restores_package_json() {
    let repository = Repository::empty();
    let manifest = "{\n  \"name\": \"app\"\n}\n";
    repository.write("package.json", manifest);
    repository.write("src/a.js", "export const a = 1;\n");
    repository.executable("npm", "#!/bin/sh\nexit 4\n");
    let (_, err, code) = repository.init_with_path(&["--preset", "standard"], "/usr/bin:/bin");
    assert_eq!((err.as_str(), code), ("[WARNING] dev.ward.application.init.InitService: event=initialization-rollback status=applied\nward: `npm install` failed with exit code 4; package.json and package-lock.json were restored.\n", Some(2)));
    assert_eq!(repository.read("package.json").as_deref(), Some(manifest));
    assert!(repository.read("package-lock.json").is_none() && repository.read("ward.toml").is_none());
}

#[test]
fn a_package_json_written_on_one_line_is_edited_in_place_and_a_second_init_changes_nothing() {
    let repository = Repository::empty();
    repository.write("package.json", "{\"name\":\"app\",\"private\":true,\"devDependencies\":{\"typescript\":\"5.6.3\"}}");
    repository.write("tsconfig.json", "{}\n");
    repository.write("src/a.ts", "export const a = 1;\n");
    repository.executable("npm", "#!/bin/sh\nexit 0\n");
    let (_, err, code) = repository.init_with_path(&["--preset", "standard"], "/usr/bin:/bin");
    assert_eq!((err.as_str(), code), ("", Some(0)));
    let edited = repository.read("package.json").expect("package.json");
    assert!(edited.starts_with("{\"name\":\"app\",\"private\":true,\"devDependencies\":{\"typescript\":\"5.6.3\",\"vitest\":\"4.0.18\""), "{edited}");
    let (_, err, code) = repository.init_with_path(&["--preset", "standard"], "/usr/bin:/bin");
    assert_eq!((err.as_str(), code), ("", Some(0)));
    assert_eq!(repository.read("package.json"), Some(edited));
}

#[test]
fn an_invalid_package_json_stops_init_with_the_file_and_the_error_position() {
    let repository = Repository::empty();
    let manifest = "{\"name\":\"app\",,}";
    repository.write("package.json", manifest);
    repository.write("src/a.js", "export const a = 1;\n");
    repository.executable("npm", "#!/bin/sh\nexit 0\n");
    let (_, err, code) = repository.init_with_path(&["--preset", "standard"], "/usr/bin:/bin");
    assert!(err.contains("package.json: it is not valid JSON: key must be a string at line 1 column 15"), "{err}");
    assert_eq!(code, Some(2));
    assert_eq!(repository.read("package.json").as_deref(), Some(manifest));
    assert!(repository.read("ward.toml").is_none());
}

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures").join(name)
}

/// A copy of the 0.12.x fixture `name`.
fn fixture(name: &str) -> Repository {
    let repository = Repository::empty();
    assert!(Command::new("cp").arg("-R").arg(format!("{}/.", fixture_dir(name).display())).arg(&repository.0).status().expect("cp").success());
    repository
}

/// A copy of the 0.12.x fixture `name`, with a wrapper that prints a Gradle version.
fn gradle_fixture(name: &str) -> Repository {
    let repository = fixture(name);
    repository.write("gradlew", GRADLE_VERSION);
    fs::set_permissions(repository.0.join("gradlew"), fs::Permissions::from_mode(0o755)).expect("chmod");
    repository
}

#[test]
fn gradle_module_and_android_builds_get_the_module_scripts_of_0_12_4() {
    let cases: [(&str, &[&str]); 2] = [("gradle-kotlin-modules", &["build.gradle.kts", "api/build.gradle.kts", "domain/build.gradle", "ward.toml"]), ("android-project", &["build.gradle.kts", "app/build.gradle.kts", "core/build.gradle.kts", "ward.toml"])];
    for (name, files) in cases {
        let repository = gradle_fixture(name);
        let (out, err, code) = repository.init(&["--preset", "strict"]);
        assert_eq!((out.as_str(), err.as_str(), code), (golden(&format!("init-{name}-strict/stdout.txt")).as_str(), "", Some(0)), "{name}");
        for file in files {
            assert_eq!(repository.read(file), Some(golden(&format!("init-{name}-strict/{file}.txt"))), "{name} {file}");
        }
    }
}

#[test]
fn a_multi_module_maven_build_gets_the_module_poms_of_0_12_4() {
    let repository = fixture("maven-multi-module");
    let (out, err, code) = repository.init(&["--preset", "strict"]);
    assert_eq!((out.as_str(), err.as_str(), code), (golden("init-maven-multi-module-strict/stdout.txt").as_str(), "", Some(0)));
    for file in ["pom.xml", "core/pom.xml", "app/pom.xml", "ward.toml"] {
        assert_eq!(repository.read(file), Some(golden(&format!("init-maven-multi-module-strict/{file}.txt"))), "{file}");
    }
    assert_eq!(repository.read("docs/pom.xml"), fs::read_to_string(fixture_dir("maven-multi-module").join("docs/pom.xml")).ok());
}

#[test]
fn the_crap_gate_follows_the_coverage_gate_of_cargo_and_dotnet_projects_with_its_report() {
    let cargo = Repository::empty();
    cargo.write("Cargo.toml", "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    cargo.write("src/main.rs", "fn main() {}\n");
    let dotnet = Repository::empty();
    dotnet.write("App.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n  </PropertyGroup>\n</Project>\n");
    dotnet.write("A.cs", "class A {}\n");
    for (repository, report, last) in [(&cargo, ".ward/reports/coverage.lcov", "cargo-test"), (&dotnet, ".ward/reports/dotnet/*/coverage.cobertura.xml", "dotnet-test")] {
        assert_eq!(repository.init_with_bin_only(&["--yes", "--gate", "crap", "--gate", last]).2, Some(2));
        assert_eq!(repository.init_with_bin_only(&["--yes", "--gate", last, "--gate", "crap", "--gate", "coverage"]).2, Some(0));
        let configuration = repository.read("ward.toml").unwrap_or_default();
        let order: Vec<&str> = configuration.lines().filter(|line| line.starts_with("[checks.")).collect();
        assert_eq!(order[..3], [format!("[checks.{last}]"), "[checks.coverage]".to_owned(), "[checks.crap]".to_owned()], "{configuration}");
        assert!(configuration.contains(&format!("[checks.crap]\nenabled = true\nprofiles = [\"pre-push\", \"ci\"]\nuses = \"crap\"\nreport = \"{report}\"\n")), "{configuration}");
    }
}
