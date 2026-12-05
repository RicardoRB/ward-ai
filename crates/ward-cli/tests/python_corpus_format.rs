//! The Healthchecks corpus through `ward format`: a copy formatted by this binary must equal a
//! copy formatted by a 0.12.x binary, file by file, with the same report and exit code.
//!
//! Only the Python files and the `.editorconfig` files are copied: the reference also formats
//! other languages, which this binary does not yet.
//!
//! Skipped unless both are set: `WARD_FORMAT_CORPUS` (the extracted Healthchecks archive, as
//! `fetch-corpora.sh` unpacks it) and `WARD_FORMAT_REFERENCE` (a 0.12.x `ward` executable).
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create");
    for entry in fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy(&entry.path(), &target);
        } else if entry.file_type().expect("type").is_file() && is_input(&target) {
            fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn is_input(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "py") || path.file_name().is_some_and(|name| name == ".editorconfig")
}

fn files(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            files(root, &path, found);
        } else {
            found.push(path.strip_prefix(root).expect("inside").to_path_buf());
        }
    }
}

fn format_copy(name: &str, corpus: &Path, binary: &Path) -> (PathBuf, Output) {
    let dir = std::env::temp_dir().join(format!("ward-corpus-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    copy(corpus, &dir);
    fs::create_dir_all(dir.join(".git")).expect("git folder");
    let out = Command::new(binary).arg("format").current_dir(&dir).output().expect("run ward format");
    (dir, out)
}

#[test]
fn formatting_a_copy_of_healthchecks_writes_the_same_files_as_the_reference() {
    let (Some(corpus), Some(reference)) = (std::env::var_os("WARD_FORMAT_CORPUS"), std::env::var_os("WARD_FORMAT_REFERENCE")) else {
        eprintln!("skipped: set WARD_FORMAT_CORPUS and WARD_FORMAT_REFERENCE");
        return;
    };
    let (corpus, reference) = (PathBuf::from(corpus), PathBuf::from(reference));
    let (expected_dir, expected) = format_copy("reference", &corpus, &reference);
    let (actual_dir, actual) = format_copy("rust", &corpus, Path::new(env!("CARGO_BIN_EXE_ward")));
    let mut all = Vec::new();
    files(&actual_dir, &actual_dir, &mut all);
    all.sort();
    let different: Vec<&PathBuf> = all
        .iter()
        .filter(|path| fs::read(expected_dir.join(path)).ok() != fs::read(actual_dir.join(path)).ok())
        .collect();
    let files_equal = all.len() - different.len();
    eprintln!("files compared: {}, equal: {files_equal}, reference exit {:?}, rust exit {:?}", all.len(), expected.status.code(), actual.status.code());
    let _ = fs::remove_dir_all(&expected_dir);
    let _ = fs::remove_dir_all(&actual_dir);
    assert!(different.is_empty(), "files that differ: {different:?}");
    assert_eq!(String::from_utf8_lossy(&actual.stdout), String::from_utf8_lossy(&expected.stdout));
    assert_eq!(String::from_utf8_lossy(&actual.stderr), String::from_utf8_lossy(&expected.stderr));
    assert_eq!(actual.status.code(), expected.status.code());
}
