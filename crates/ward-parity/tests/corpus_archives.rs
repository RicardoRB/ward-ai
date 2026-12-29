//! The corpus jobs download only archives that match the pins of the committed corpus reports:
//! `testdata/corpus/archives.txt` (`group name sha256 url`) lists exactly the archives whose hashes
//! the reports under `testdata/benchmark/` name, and `fetch-corpora.sh` refuses an archive whose
//! sha-256 differs from its pin before anything is unpacked.
// The fetch script is a POSIX shell script that calls tar and curl.
#![cfg(unix)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ward-corpus-archives-{}-{name}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("remove the old folder");
    }
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The manifest lines as `name -> (group, sha256)`, each line checked for its shape.
fn manifest() -> BTreeMap<String, (String, String)> {
    let text = fs::read_to_string(testdata().join("corpus/archives.txt")).expect("archives.txt");
    let mut entries = BTreeMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let [group, name, sha, url] = fields[..] else { panic!("not `group name sha256 url`: {line}") };
        assert!(is_plain_name(group) && is_plain_name(name), "group and name must be plain folder names: {line}");
        assert!(sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "not a sha-256: {line}");
        assert!(url.starts_with("https://") && url.ends_with(".tar.gz"), "not an https tar.gz URL: {line}");
        assert!(entries.insert(name.to_owned(), (group.to_owned(), sha.to_owned())).is_none(), "{name} is listed twice");
    }
    entries
}

/// The pins of every committed report: header lines `# <name> <version>, archive sha-256 <hash>.`
/// name their project; `# Archive sha-256 <hash>.` pins a report of one unnamed project.
fn report_pins() -> Vec<(Option<String>, String)> {
    let mut pins = Vec::new();
    let mut reports: Vec<PathBuf> = fs::read_dir(testdata().join("benchmark")).expect("benchmark/").flatten().map(|entry| entry.path()).collect();
    reports.sort();
    for report in reports.iter().filter(|path| path.to_string_lossy().ends_with("report.txt")) {
        for line in fs::read_to_string(report).expect("report").lines() {
            let Some(header) = line.strip_prefix("# ") else { continue };
            let Some((head, tail)) = header.split_once("rchive sha-256 ") else { continue };
            let hash: String = tail.chars().take_while(char::is_ascii_hexdigit).collect();
            let name = head.strip_suffix(", a").and_then(|named| named.split_whitespace().next()).map(str::to_owned);
            pins.push((name, hash));
        }
    }
    pins
}

#[test]
fn the_manifest_holds_exactly_the_pins_of_the_corpus_reports() {
    let manifest = manifest();
    let pins = report_pins();
    assert!(!pins.is_empty());
    for (name, hash) in pins.iter().filter_map(|(name, hash)| Some((name.as_ref()?, hash))) {
        assert_eq!(manifest.get(name).map(|(_, sha)| sha), Some(hash), "the pin of {name} in its report");
    }
    let pinned: BTreeSet<&String> = pins.iter().map(|(_, hash)| hash).collect();
    let listed: BTreeSet<&String> = manifest.values().map(|(_, sha)| sha).collect();
    assert_eq!(listed, pinned, "archives.txt and the report pins differ");
}

/// A tar.gz with one file below `top/`, made by the system tar.
fn tar(dir: &Path) -> PathBuf {
    let source = dir.join("src/top");
    fs::create_dir_all(&source).expect("src");
    fs::write(source.join("File.java"), "class File {}\n").expect("write");
    let archive = dir.join("served.tar.gz");
    let status = Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(dir.join("src")).arg("top").status().expect("tar runs");
    assert!(status.success());
    archive
}

fn sha256(file: &Path) -> String {
    let output = Command::new("shasum").args(["-a", "256"]).arg(file).output().or_else(|_| Command::new("sha256sum").arg(file).output()).expect("a sha-256 tool");
    String::from_utf8_lossy(&output.stdout).split_whitespace().next().expect("hash").to_owned()
}

fn fetch(dir: &Path, sha: &str, archive: &Path) -> Output {
    let manifest = dir.join("manifest.txt");
    fs::write(&manifest, format!("java commons {sha} file://{}\n", archive.display())).expect("manifest");
    Command::new("sh").arg(testdata().join("corpus/fetch-corpora.sh")).arg(&manifest).arg(dir.join("cache")).arg(dir.join("out")).output().expect("sh runs")
}

#[test]
fn a_tampered_archive_fails_before_anything_is_unpacked() {
    let dir = scratch("tampered");
    let archive = tar(&dir);
    let run = fetch(&dir, &"0".repeat(64), &archive);
    let output = String::from_utf8_lossy(&run.stderr).into_owned();
    let unpacked = dir.join("out/java").exists();
    fs::remove_dir_all(&dir).expect("clean up");
    assert!(!run.status.success());
    assert!(output.contains("sha-256 mismatch"), "{output}");
    assert!(!unpacked);
}

#[test]
fn an_archive_with_the_pinned_hash_is_unpacked_and_linked() {
    let dir = scratch("pinned");
    let archive = tar(&dir);
    let run = fetch(&dir, &sha256(&archive), &archive);
    let (file, link) = (dir.join("out/java/top/File.java").exists(), dir.join("out/archives/java/commons.tar.gz").exists());
    fs::remove_dir_all(&dir).expect("clean up");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(file && link);
}

#[test]
fn the_group_filter_fetches_only_the_named_groups() {
    let dir = scratch("groups");
    let archive = tar(&dir);
    let sha = sha256(&archive);
    let manifest = dir.join("manifest.txt");
    let url = format!("file://{}", archive.display());
    fs::write(&manifest, format!("kotlin one {sha} {url}\ntypescript two {sha} {url}\njavascript three {sha} {url}\n")).expect("manifest");
    let run = Command::new("sh")
        .arg(testdata().join("corpus/fetch-corpora.sh"))
        .args([&manifest, &dir.join("cache"), &dir.join("out")])
        .arg("kotlin javascript")
        .output()
        .expect("sh runs");
    let present = |path: &str| dir.join("out").join(path).exists();
    let seen = (present("kotlin/top"), present("javascript/top"), present("typescript"), present("archives/typescript"));
    fs::remove_dir_all(&dir).expect("clean up");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(seen, (true, true, false, false));
}
