//! `GitRevisionFiles` over a real repository made with the `git` program.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use ward_native_gates::domain::api_compat::{RevisionFiles, WorkingFiles};
use ward_native_gates::infrastructure::api_compat::{FileSystemWorkingFiles, GitRevisionFiles};
use ward_native_gates::infrastructure::process::ProcessRunner;

fn git(root: &Path, arguments: &[&str]) {
    let status = ward_native_gates::infrastructure::process::git_command()
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(arguments)
        .current_dir(root)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {arguments:?}");
}

fn repository(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("ward-api-compat-git-{name}-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    fs::create_dir_all(root.join("src/p")).expect("folder");
    git(&root, &["init", "-q"]);
    fs::write(root.join("src/p/A.java"), "class A {}\n").expect("file");
    fs::write(root.join("pom.xml"), "<project/>\n").expect("file");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "one"]);
    git(&root, &["tag", "v1.0.0"]);
    fs::write(root.join("src/p/B.java"), "class B {}\n").expect("file");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "two"]);
    root
}

#[test]
fn revisions_tags_and_files_are_read_through_git() {
    let root = repository("read");
    let git = GitRevisionFiles::new(Rc::new(ProcessRunner));
    let head = git.resolve(&root, "HEAD").expect("head");
    let base = git.resolve(&root, "refs/tags/v1.0.0").expect("tag");
    assert_ne!(head, base);
    assert_eq!(git.resolve(&root, "no-such-ref"), None);
    assert_eq!(git.tags_reachable_from(&root, &head), ["v1.0.0"]);
    assert!(git.tags_at(&root, &head).is_empty());
    assert_eq!(git.tags_at(&root, &base), ["v1.0.0"]);
    assert!(!git.is_shallow(&root));
    let snapshot = git.open(&root, &base);
    assert_eq!(snapshot.files("src"), ["p/A.java"]);
    assert_eq!(snapshot.files(""), ["pom.xml", "src/p/A.java"]);
    assert_eq!(snapshot.read("src/p/A.java").expect("read").as_deref(), Some("class A {}\n"));
    assert_eq!(snapshot.read("src/p/B.java").expect("read"), None);
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
}

#[test]
fn a_folder_that_is_no_repository_has_no_commit_and_no_files() {
    let root = std::env::temp_dir().join(format!("ward-api-compat-none-{}", std::process::id()));
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    fs::create_dir_all(&root).expect("folder");
    let git = GitRevisionFiles::new(Rc::new(ProcessRunner));
    // An empty temp folder is below no repository on a normal machine; skip if one is found above.
    if git.resolve(&root, "HEAD").is_none() {
        assert!(git.open(&root, "HEAD").files("").is_empty());
        assert!(git.tags_reachable_from(&root, "HEAD").is_empty());
    }
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
}

#[test]
fn the_working_tree_lists_files_sorted_and_reads_text() {
    let root = repository("working");
    let working = FileSystemWorkingFiles;
    assert_eq!(working.files(&root, "src"), ["p/A.java", "p/B.java"]);
    assert!(working.files(&root, "missing").is_empty());
    assert_eq!(working.read(&root, "pom.xml").as_deref(), Some("<project/>\n"));
    assert_eq!(working.read(&root, "missing.txt"), None);
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
}
