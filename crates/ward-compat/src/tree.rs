//! Copies, removes and restores the files that a matrix adds to a project.

use std::fs;
use std::path::{Path, PathBuf};

/// Every regular file under `root`, as paths relative to it, sorted.
pub fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect(root, Path::new(""), &mut found);
    found.sort();
    found
}

fn collect(root: &Path, relative: &Path, found: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(root.join(relative)).unwrap_or_else(|e| panic!("{}: {e}", root.join(relative).display()));
    for entry in entries {
        let entry = entry.expect("a readable entry");
        let child = relative.join(entry.file_name());
        if entry.file_type().expect("a file type").is_dir() {
            collect(root, &child, found);
        } else {
            found.push(child);
        }
    }
}

/// Copies one file with a fresh modification time and the source's permissions. `fs::copy` keeps
/// the source's time on macOS, so a build tool that compares times would take a seeded file for
/// the one it built before.
fn copy_file(from: &Path, to: &Path) {
    fs::write(to, fs::read(from).expect("read a file")).unwrap_or_else(|e| panic!("write {}: {e}", to.display()));
    fs::set_permissions(to, fs::metadata(from).expect("metadata").permissions()).expect("copy the permissions");
}

/// Copies every file of `source` into `target`, replacing what is there; permissions are kept, so
/// a wrapper script stays executable.
pub fn copy(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("create the target");
    for relative in files(source) {
        let destination = target.join(&relative);
        fs::create_dir_all(destination.parent().expect("a parent")).expect("create a folder");
        copy_file(&source.join(&relative), &destination);
    }
}

/// Deletes from `target` each file that `added` holds, undoing [`copy`].
pub fn remove(added: &Path, target: &Path) {
    for relative in files(added) {
        fs::remove_file(target.join(&relative)).unwrap_or_else(|e| panic!("remove {}: {e}", relative.display()));
    }
}

/// Undoes [`copy`] of `added` over a project built from `fixture`: a file the fixture has comes
/// back as the fixture wrote it, and a file only `added` holds is deleted.
pub fn restore(added: &Path, fixture: &Path, target: &Path) {
    for relative in files(added) {
        let original = fixture.join(&relative);
        if original.exists() {
            copy_file(&original, &target.join(&relative));
        } else {
            fs::remove_file(target.join(&relative)).expect("remove an added file");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-compat-tree-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    fn write(root: &Path, relative: &str, text: &str) {
        let file = root.join(relative);
        fs::create_dir_all(file.parent().expect("parent")).expect("folder");
        fs::write(file, text).expect("write");
    }

    #[test]
    fn restore_brings_back_a_fixture_file_and_deletes_an_added_one() {
        let root = scratch("restore");
        let (fixture, added, project) = (root.join("fixture"), root.join("added"), root.join("project"));
        write(&fixture, "src/a.txt", "original");
        write(&added, "src/a.txt", "seeded");
        write(&added, "src/b.txt", "new");
        copy(&fixture, &project);
        copy(&added, &project);
        assert_eq!(fs::read_to_string(project.join("src/a.txt")).expect("a"), "seeded");

        restore(&added, &fixture, &project);

        assert_eq!(fs::read_to_string(project.join("src/a.txt")).expect("a"), "original");
        assert!(!project.join("src/b.txt").exists());
        fs::remove_dir_all(root).expect("clean up");
    }

    #[test]
    fn a_copy_has_a_fresh_modification_time() {
        let root = scratch("mtime");
        write(&root, "from/a.txt", "a");
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        fs::File::options().write(true).open(root.join("from/a.txt")).expect("open").set_modified(old).expect("set the time");
        copy(&root.join("from"), &root.join("to"));
        assert!(fs::metadata(root.join("to/a.txt")).expect("copy").modified().expect("time") > old);
        fs::remove_dir_all(root).expect("clean up");
    }

    #[test]
    fn remove_deletes_only_the_added_files() {
        let root = scratch("remove");
        let (added, project) = (root.join("added"), root.join("project"));
        write(&added, "x/new.txt", "n");
        write(&project, "x/new.txt", "n");
        write(&project, "x/keep.txt", "k");
        remove(&added, &project);
        assert_eq!(files(&project), [PathBuf::from("x/keep.txt")]);
        fs::remove_dir_all(root).expect("clean up");
    }
}
