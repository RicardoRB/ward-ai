//! Scenarios of #1295 for `ward hotspots`, run through the real binary on a repository the test
//! builds with `git`.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Repository(PathBuf);

impl Repository {
    fn new(git: bool) -> Repository {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-hotspots-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&dir).expect("create");
        let repository = Repository(fs::canonicalize(dir).expect("temp dir"));
        if git {
            repository.git(&["init", "-q"]);
        }
        repository
    }

    fn git(&self, args: &[&str]) -> Output {
        let out = self.git_dated(args, "2026-12-01T12:00:00");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        out
    }

    fn git_dated(&self, args: &[&str], date: &str) -> Output {
        let mut command = Command::new("git");
        command.args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"]).args(args).current_dir(&self.0);
        command.env("GIT_AUTHOR_DATE", date).env("GIT_COMMITTER_DATE", date);
        ward_native_gates::infrastructure::process::isolate_git(&mut command).output().expect("run git")
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        fs::write(path, text).expect("write");
    }

    fn commit(&self, message: &str, date: &str) {
        self.git(&["add", "-A"]);
        let out = self.git_dated(&["commit", "-q", "-m", message], date);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }

    fn ward(&self, args: &[&str]) -> (String, String, Option<i32>) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ward"));
        command.arg("hotspots").args(args).current_dir(&self.0).env("WARD_NO_UPDATE_CHECK", "1");
        let out = ward_native_gates::infrastructure::process::isolate_git(&mut command).output().expect("run");
        (String::from_utf8(out.stdout).expect("utf-8"), String::from_utf8(out.stderr).expect("utf-8"), out.status.code())
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

const BUSY: &str = "fn busy(a: i32) -> i32 {\n    if a > 1 { return 1; }\n    if a > 2 { return 2; }\n    if a > 3 { return 3; }\n    0\n}\n";
const CALM: &str = "fn calm() -> i32 {\n    1\n}\n";

/// `src/busy.rs` (complexity 4) changes three times, `src/calm.rs` (1) four times, and a notes file often.
fn history() -> Repository {
    let repository = Repository::new(true);
    repository.write("src/busy.rs", BUSY);
    repository.write("src/calm.rs", CALM);
    repository.write("notes.md", "one\n");
    repository.commit("first", "2026-12-01T12:00:00");
    for round in 0..3 {
        repository.write("src/busy.rs", &format!("{BUSY}// {round}\n"));
        repository.write("src/calm.rs", &format!("{CALM}// {round}\n"));
        repository.write("notes.md", &format!("note {round}\n"));
        repository.commit("again", "2026-12-02T12:00:00");
    }
    repository.write("src/calm.rs", &format!("{CALM}// last\n"));
    repository.commit("calm", "2026-12-03T12:00:00");
    repository
}

#[test]
fn files_rank_by_commits_times_complexity_with_their_worst_functions() {
    let repository = history();
    let (text, _, code) = repository.ward(&["--since", "2026-11-01"]);
    assert_eq!(code, Some(0), "{text}");
    // busy: 4 commits x 4 = 16; calm: 5 commits x 1 = 5; notes.md is not analysed.
    let busy = text.find("src/busy.rs").expect("busy listed");
    let calm = text.find("src/calm.rs").expect("calm listed");
    assert!(busy < calm, "{text}");
    assert!(text.contains("commits 4  complexity 4  score 16"), "{text}");
    assert!(text.contains("commits 5  complexity 1  score 5"), "{text}");
    assert!(text.contains("line 1  complexity 4"), "{text}");
    assert!(!text.contains("notes.md"), "{text}");
}

#[test]
fn json_goes_alone_to_stdout_and_top_cuts_the_list() {
    let repository = history();
    let (stdout, _, code) = repository.ward(&["--since", "2026-11-01", "--format", "json", "--top", "1"]);
    assert_eq!(code, Some(0));
    let document: serde_json::Value = serde_json::from_str(&stdout).expect("only JSON on stdout");
    let hotspots = document["hotspots"].as_array().expect("hotspots");
    assert_eq!(hotspots.len(), 1);
    assert_eq!(hotspots[0]["path"], "src/busy.rs");
    assert_eq!((hotspots[0]["commits"].as_u64(), hotspots[0]["complexity"].as_u64(), hotspots[0]["score"].as_u64()), (Some(4), Some(4), Some(16)));
    assert_eq!(hotspots[0]["functions"][0]["line"], 1);
    assert_eq!(document["commits"], 5);
}

#[test]
fn since_leaves_out_the_commits_before_it() {
    let repository = history();
    let (stdout, _, code) = repository.ward(&["--since", "2026-12-03", "--format", "json"]);
    assert_eq!(code, Some(0));
    let document: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    let hotspots = document["hotspots"].as_array().expect("hotspots");
    assert_eq!(hotspots.len(), 1);
    assert_eq!((hotspots[0]["path"].as_str(), hotspots[0]["commits"].as_u64()), (Some("src/calm.rs"), Some(1)));
}

#[test]
fn renamed_deleted_and_generated_files_follow_the_current_path_or_are_left_out() {
    let repository = Repository::new(true);
    repository.write("src/old.rs", BUSY);
    repository.write("src/gone.rs", BUSY);
    repository.write("gen/api.rs", &format!("// @generated\n{BUSY}"));
    repository.commit("first", "2026-12-01T12:00:00");
    repository.write("src/old.rs", &format!("{BUSY}// edit\n"));
    repository.write("gen/api.rs", &format!("// @generated\n{BUSY}// edit\n"));
    repository.commit("edit", "2026-12-02T12:00:00");
    repository.git(&["mv", "src/old.rs", "src/new.rs"]);
    repository.commit("rename", "2026-12-03T12:00:00");
    repository.git(&["rm", "-q", "src/gone.rs"]);
    repository.commit("delete", "2026-12-04T12:00:00");
    let (stdout, _, code) = repository.ward(&["--since", "2026-11-01", "--format", "json"]);
    assert_eq!(code, Some(0));
    let document: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    let hotspots = document["hotspots"].as_array().expect("hotspots");
    assert_eq!(hotspots.len(), 1, "{stdout}");
    assert_eq!((hotspots[0]["path"].as_str(), hotspots[0]["commits"].as_u64()), (Some("src/new.rs"), Some(3)));
}

#[test]
fn a_folder_that_is_not_a_repository_is_an_error_not_a_list_of_complexity() {
    let repository = Repository::new(false);
    repository.write("src/busy.rs", BUSY);
    let (stdout, stderr, code) = repository.ward(&[]);
    assert_eq!(code, Some(2));
    assert!(stdout.is_empty(), "{stdout}");
    assert!(stderr.contains("not inside a Git repository"), "{stderr}");
    let (json, _, code) = repository.ward(&["--format", "json"]);
    assert_eq!(code, Some(2));
    let document: serde_json::Value = serde_json::from_str(&json).expect("json error");
    assert_eq!(document["status"], "ERROR");
}

#[test]
fn a_shallow_clone_is_an_error() {
    let source = history();
    let clone = Repository::new(false);
    let url = file_url(&source.0);
    let out = Command::new("git").args(["clone", "-q", "--depth", "1", &url, "."]).current_dir(&clone.0).output().expect("clone");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let (_, stderr, code) = clone.ward(&["--since", "2026-11-01"]);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("shallow clone"), "{stderr}");
}

/// A `file://` URL git accepts on every platform: a Windows path loses its `\\?\` prefix and its
/// backslashes, so `C:\x` becomes `file:///C:/x`.
fn file_url(path: &Path) -> String {
    let text = path.display().to_string();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text).replace('\\', "/");
    if text.starts_with('/') { format!("file://{text}") } else { format!("file:///{text}") }
}

#[test]
fn a_bad_period_or_size_is_a_usage_error() {
    let repository = history();
    let (_, stderr, code) = repository.ward(&["--since", "soon"]);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("--since"), "{stderr}");
    let (_, stderr, code) = repository.ward(&["--top", "0"]);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("--top"), "{stderr}");
}
