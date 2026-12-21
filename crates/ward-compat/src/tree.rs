//! Copies, removes and restores the files that a matrix adds to a project.

use crate::at;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Every regular file under `root`, as paths relative to it, sorted.
///
/// # Errors
/// When a folder or an entry cannot be read.
pub fn files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    collect(root, Path::new(""), &mut found)?;
    found.sort();
    Ok(found)
}

fn collect(root: &Path, relative: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    let folder = root.join(relative);
    for entry in fs::read_dir(&folder).map_err(|e| at(&folder, &e))? {
        let entry = entry.map_err(|e| at(&folder, &e))?;
        let child = relative.join(entry.file_name());
        if entry.file_type().map_err(|e| at(&child, &e))?.is_dir() {
            collect(root, &child, found)?;
        } else {
            found.push(child);
        }
    }
    Ok(())
}

/// Copies one file with a fresh modification time and the source's permissions. `fs::copy` keeps
/// the source's time on macOS, so a build tool that compares times would take a seeded file for
/// the one it built before.
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    let bytes = fs::read(from).map_err(|e| at(from, &e))?;
    fs::write(to, bytes).map_err(|e| at(to, &e))?;
    let permissions = fs::metadata(from).map_err(|e| at(from, &e))?.permissions();
    fs::set_permissions(to, permissions).map_err(|e| at(to, &e))
}

/// Copies every file of `source` into `target`, replacing what is there; permissions are kept, so
/// a wrapper script stays executable.
///
/// # Errors
/// When a file cannot be read or written.
pub fn copy(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target).map_err(|e| at(target, &e))?;
    for relative in files(source)? {
        let destination = target.join(&relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|e| at(parent, &e))?;
        }
        copy_file(&source.join(&relative), &destination)?;
    }
    Ok(())
}

/// Deletes from `target` each file that `added` holds, undoing [`copy`].
///
/// # Errors
/// When a file cannot be deleted.
pub fn remove(added: &Path, target: &Path) -> io::Result<()> {
    for relative in files(added)? {
        let file = target.join(&relative);
        fs::remove_file(&file).map_err(|e| at(&file, &e))?;
    }
    Ok(())
}

/// Undoes [`copy`] of `added` over a project built from `fixture`: a file the fixture has comes
/// back as the fixture wrote it, and a file only `added` holds is deleted.
///
/// # Errors
/// When a file cannot be copied or deleted.
pub fn restore(added: &Path, fixture: &Path, target: &Path) -> io::Result<()> {
    for relative in files(added)? {
        let original = fixture.join(&relative);
        let file = target.join(&relative);
        if original.exists() {
            copy_file(&original, &file)?;
        } else {
            fs::remove_file(&file).map_err(|e| at(&file, &e))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-compat-tree-{}-{name}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean");
        }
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
        copy(&fixture, &project).expect("copy");
        copy(&added, &project).expect("copy");
        assert_eq!(fs::read_to_string(project.join("src/a.txt")).expect("a"), "seeded");

        restore(&added, &fixture, &project).expect("restore");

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
        copy(&root.join("from"), &root.join("to")).expect("copy");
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
        remove(&added, &project).expect("remove");
        assert_eq!(files(&project).expect("files"), [PathBuf::from("x/keep.txt")]);
        fs::remove_dir_all(root).expect("clean up");
    }
}
