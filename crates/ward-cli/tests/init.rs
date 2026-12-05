//! Scenarios of #1056 for `ward init`, run through the real binary with a fake `uv` on the path; the
//! golden files are what 0.12.4 prints and writes for the same projects (`tests/golden/init-*`).
#![forbid(unsafe_code)]
// The fake `uv` is a shell script.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const PYPROJECT: &str = "[project]\nname = \"x\"\nversion = \"0.1.0\"\nrequires-python = \">=3.11\"\n";

struct Repository(PathBuf);

impl Repository {
    /// A uv project with the package `x` and its features `billing` and `orders`.
    fn uv(uv_script: &str) -> Repository {
        let repository = Repository::empty();
        repository.write("pyproject.toml", PYPROJECT);
        repository.write("uv.lock", "");
        for file in ["x/__init__.py", "x/billing/__init__.py", "x/orders/__init__.py"] {
            repository.write(file, "");
        }
        repository.write("bin/uv", uv_script);
        fs::set_permissions(repository.0.join("bin/uv"), fs::Permissions::from_mode(0o755)).expect("chmod");
        repository
    }

    fn empty() -> Repository {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-init-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&dir).expect("create");
        let repository = Repository(fs::canonicalize(dir).expect("temp dir"));
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&repository.0).status().expect("git").success());
        repository
    }

    fn init(&self, args: &[&str]) -> (String, String, Option<i32>) {
        let path = format!("{}:{}", self.0.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        let out: Output = Command::new(env!("CARGO_BIN_EXE_ward")).arg("init").args(args).current_dir(&self.0).env("PATH", path).stdin(Stdio::null()).output().expect("run");
        let root = self.0.display().to_string();
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("utf-8").replace(&root, "ROOT");
        (text(out.stdout), text(out.stderr), out.status.code())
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

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn golden(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)).expect("golden")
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
fn a_dry_run_lists_a_conflict_and_changes_nothing() {
    let repository = Repository::empty();
    repository.write("requirements.txt", "requests==2.32.0\n");
    assert_eq!(repository.init(&["--yes", "--dry-run"]), (golden("init-pip-dry-run.txt"), String::new(), Some(0)));
    let (_, err, code) = repository.init(&["--yes"]);
    assert_eq!(code, Some(2));
    assert_eq!(err, "ward: Cannot initialize ROOT: the selected changes conflict with user-owned content (pip installs into .venv, which this project does not have. Create it with `python -m venv .venv`, then run init again.). No files were changed.\n");
    assert_eq!(repository.read("ward.toml"), None);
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
fn wrong_options_name_the_supported_values() {
    let repository = Repository::uv(SUCCEEDS);
    assert_eq!(repository.init(&["--preset", "none"]).1, "ward: Unknown preset 'none'. Supported presets: standard, strict, agent\n");
    assert_eq!(repository.init(&["--yes", "--architecture", "onion"]).1, "ward: Unknown architecture 'onion'. Supported architectures: layered, hexagonal, clean\n");
    let (out, err, code) = repository.init(&["--yes", "--integration", "none,claude-code"]);
    assert!(out.ends_with("Selected quality gate 'coverage': AVAILABLE\n"));
    assert_eq!((err.as_str(), code), ("ward: The no-integration choice cannot be combined with another integration.\n", Some(2)));
    assert!(repository.init(&["--gate", "jest"]).1.starts_with("ward: Unknown quality gate 'jest'. Supported gates: [tests, compile, "));
    assert_eq!(repository.read("ward.toml"), None);
}

#[test]
fn what_this_build_does_not_write_yet_is_refused() {
    let repository = Repository::uv(SUCCEEDS);
    assert_eq!(repository.init(&["--yes", "--ci", "github"]).1, "ward: ward init --ci is not available in the Rust build yet: it would write its files. Use Ward 0.12.x for it.\n");
    let maven = Repository::empty();
    maven.write("pom.xml", "<project/>\n");
    assert_eq!(maven.init(&["--yes"]).1, "ward: ward init in the Rust build configures Python projects only so far; use Ward 0.12.x for this Maven project.\n");
    assert_eq!(Repository::empty().init(&["--yes"]).1, "ward: No supported project detected in ..\n");
}
