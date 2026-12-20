//! Reads the text files of a project working tree for the secret rules.

use crate::domain::secrets::TextFile;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const BINARY_PROBE: usize = 8 * 1024;
const SKIPPED: [&str; 7] = ["target", "build", "dist", "node_modules", "mutants", ".git", ".ward"];

/// The files read, the ones that could not be read, and the ones too large to scan.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TextRead {
    pub files: Vec<TextFile>,
    pub errors: Vec<String>,
    pub too_large: Vec<String>,
}

/// Reads every text file under `root`, or only `focus` (root-relative) when it is not empty.
/// `ignored` holds the paths Git ignores (folders end with `/`); `excluded` drops a path.
pub fn read_text(root: &Path, focus: &[String], ignored: &BTreeSet<String>, excluded: &dyn Fn(&str) -> bool) -> TextRead {
    let mut read = TextRead::default();
    if focus.is_empty() {
        walk(root, root, ignored, excluded, &mut read);
    } else {
        for path in focus {
            edited(root, path, ignored, excluded, &mut read);
        }
    }
    read.files.sort_by(|left, right| left.path.cmp(&right.path));
    log::debug!("event=secrets-read files={} errors={} too-large={}", read.files.len(), read.errors.len(), read.too_large.len());
    read
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root).unwrap_or(file).to_string_lossy().replace('\\', "/")
}

fn walk(root: &Path, directory: &Path, ignored: &BTreeSet<String>, excluded: &dyn Fn(&str) -> bool, read: &mut TextRead) {
    let Ok(entries) = fs::read_dir(directory) else {
        read.errors.push(format!("{}: the directory could not be read", relative(root, directory)));
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let shown = relative(root, &path);
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if !SKIPPED.contains(&name.as_str()) && !ignored.contains(&format!("{shown}/")) {
                walk(root, &path, ignored, excluded, read);
            }
        } else if kind.is_file() {
            add(&path, &shown, ignored, excluded, read);
        }
    }
}

fn edited(root: &Path, path: &str, ignored: &BTreeSet<String>, excluded: &dyn Fn(&str) -> bool, read: &mut TextRead) {
    let parts: Vec<&str> = path.split('/').collect();
    let folders = &parts[..parts.len().saturating_sub(1)];
    let inside_skipped = folders.iter().any(|part| SKIPPED.contains(part));
    let covered = ignored.contains(path) || (1..=folders.len()).any(|count| ignored.contains(&format!("{}/", folders[..count].join("/"))));
    let file = root.join(path);
    if file.is_file() && !inside_skipped && !covered {
        add(&file, path, ignored, excluded, read);
    }
}

fn add(file: &Path, shown: &str, ignored: &BTreeSet<String>, excluded: &dyn Fn(&str) -> bool, read: &mut TextRead) {
    if ignored.contains(shown) || excluded(shown) {
        return;
    }
    match fs::metadata(file).map(|meta| meta.len()) {
        Ok(size) if size > MAX_BYTES => read.too_large.push(shown.to_owned()),
        Ok(_) => match fs::read(file) {
            Ok(bytes) if bytes.iter().take(BINARY_PROBE).any(|byte| *byte == 0) => {}
            Ok(bytes) => read.files.push(TextFile { path: shown.to_owned(), text: decode(&bytes) }),
            Err(_) => read.errors.push(format!("{shown}: the file could not be read")),
        },
        Err(_) => read.errors.push(format!("{shown}: the file could not be read")),
    }
}

/// UTF-8, or Latin-1 when the bytes are not valid UTF-8, as the 0.12.x reader does.
fn decode(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|byte| char::from(*byte)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-text-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean");
        }
        assert!(fs::create_dir_all(dir.join("src")).is_ok() && fs::create_dir_all(dir.join("node_modules/x")).is_ok());
        dir
    }

    #[test]
    fn a_walk_skips_build_output_binary_ignored_and_excluded_files() {
        let dir = scratch("walk");
        for (path, body) in [("src/a.txt", &b"a"[..]), ("src/bin.dat", b"a\0b"), ("src/skip.txt", b"s"), ("src/ign.txt", b"i"), ("node_modules/x/n.txt", b"n"), ("src/latin.txt", &[0xE9])] {
            assert!(fs::write(dir.join(path), body).is_ok());
        }
        let ignored: BTreeSet<String> = ["src/ign.txt".to_owned()].into();
        let read = read_text(&dir, &[], &ignored, &|path| path == "src/skip.txt");
        let paths: Vec<&str> = read.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["src/a.txt", "src/latin.txt"]);
        assert_eq!(read.files[1].text, "é");
        assert!(read.errors.is_empty() && read.too_large.is_empty());
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn focused_paths_are_read_unless_ignored_skipped_or_missing() {
        let dir = scratch("focus");
        assert!(fs::write(dir.join("src/a.txt"), "x").is_ok() && fs::write(dir.join("node_modules/x/n.txt"), "x").is_ok());
        let ignored: BTreeSet<String> = ["src/".to_owned()].into();
        let focus = |paths: &[&str], ignored: &BTreeSet<String>| {
            let wanted: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
            read_text(&dir, &wanted, ignored, &|_| false).files.len()
        };
        assert_eq!(focus(&["src/a.txt", "node_modules/x/n.txt", "gone.txt"], &BTreeSet::new()), 1);
        assert_eq!(focus(&["src/a.txt"], &ignored), 0);
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
