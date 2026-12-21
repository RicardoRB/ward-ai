//! Ownership-marked integration files: a file is Ward's when it carries the marker, and Ward never
//! overwrites or removes one that does not.

use crate::infrastructure::best_effort::best_effort;
use crate::domain::agent::{FileAction, IntegrationResult, IntegrationStatus, PlannedFileChange};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const PRESERVED: &str = "Existing user-owned integration preserved; resolve the conflict explicitly.";
pub const PRESENT: &str = "Ward integration is already present.";

/// Whether `target` exists and carries `marker`.
pub fn owned(target: &Path, marker: &str) -> Result<bool, String> {
    if !target.exists() {
        return Ok(false);
    }
    Ok(read(target)?.contains(marker))
}

/// Whether `target` exists and carries `marker`; an unreadable file is not owned.
pub fn owned_or_not(target: &Path, marker: &str) -> bool {
    owned(target, marker).unwrap_or(false)
}

pub fn read(file: &Path) -> Result<String, String> {
    fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))
}

pub fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Gives `file` the permissions `rwxr-xr-x`.
pub fn make_executable(file: &Path) -> Result<(), String> {
    set_mode(file, 0o755)
}

#[cfg(unix)]
fn set_mode(file: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(mode)).map_err(|error| format!("{}: {error}", file.display()))
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) -> Result<(), String> {
    Ok(())
}

fn conflict(target: &Path, message: &str) -> IntegrationResult {
    IntegrationResult::new(IntegrationStatus::Conflict, vec![display(target)], message)
}

/// The conflict of a user-owned `target`, or `None` when it is absent or Ward's.
pub fn preflight(target: &Path, marker: &str) -> Result<Option<IntegrationResult>, String> {
    if !target.exists() || owned(target, marker)? {
        return Ok(None);
    }
    Ok(Some(conflict(target, PRESERVED)))
}

/// One result for several files: the first conflict as is, else the files changed or removed.
pub fn combine(results: Vec<(PathBuf, IntegrationResult)>, present: &str, changed_message: &str) -> IntegrationResult {
    if let Some((_, conflict)) = results.iter().find(|(_, result)| result.status == IntegrationStatus::Conflict) {
        return conflict.clone();
    }
    let changed: Vec<String> = results
        .iter()
        .filter(|(_, result)| matches!(result.status, IntegrationStatus::Changed | IntegrationStatus::Removed))
        .map(|(path, _)| display(path))
        .collect();
    if changed.is_empty() {
        IntegrationResult::new(IntegrationStatus::AlreadyPresent, changed, present)
    } else {
        IntegrationResult::new(IntegrationStatus::Changed, changed, changed_message)
    }
}

/// What writing `content` to an ownership-marked `target` would do; [`install_or_refresh`] acts on
/// this decision, so a plan built from it matches the write.
pub fn decide(target: &Path, marker: &str, content: &str) -> Result<FileAction, String> {
    if !target.exists() {
        return Ok(FileAction::Create);
    }
    if !owned(target, marker)? {
        return Ok(FileAction::Conflict);
    }
    Ok(if read(target)? == content { FileAction::Unchanged } else { FileAction::Modify })
}

pub fn install_or_refresh(target: &Path, marker: &str, content: &str, message: &str) -> Result<IntegrationResult, String> {
    match decide(target, marker, content)? {
        FileAction::Conflict => Ok(conflict(target, PRESERVED)),
        FileAction::Unchanged => Ok(IntegrationResult::new(IntegrationStatus::AlreadyPresent, Vec::new(), PRESENT)),
        _ => {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            atomic_write(target, content)?;
            Ok(IntegrationResult::new(IntegrationStatus::Changed, vec![display(target)], message))
        }
    }
}

/// Deletes an ownership-marked `target`; refuses one Ward does not own.
pub fn remove(target: &Path, marker: &str, message: &str) -> Result<IntegrationResult, String> {
    if !target.exists() {
        return Ok(IntegrationResult::new(IntegrationStatus::NotFound, Vec::new(), message));
    }
    if !owned(target, marker)? {
        return Ok(conflict(target, "Refusing to remove an integration not owned by Ward."));
    }
    delete(target)?;
    Ok(IntegrationResult::new(IntegrationStatus::Removed, vec![display(target)], message))
}

pub fn delete(file: &Path) -> Result<(), String> {
    fs::remove_file(file).map_err(|error| format!("{}: {error}", file.display()))
}

/// Writes through a temporary file in the same directory, created `rw-------` as Java's
/// `Files.createTempFile` does, then moved over `target`.
fn atomic_write(target: &Path, content: &str) -> Result<(), String> {
    let parent = target.parent().unwrap_or(Path::new("."));
    let temporary = parent.join(format!(".ward-{}-{}.tmp", std::process::id(), unique()));
    let written = create_private(&temporary).and_then(|mut file| file.write_all(content.as_bytes())).and_then(|()| fs::rename(&temporary, target));
    best_effort("temporary-file-removal-failed", fs::remove_file(&temporary));
    written.map_err(|error| format!("{}: {error}", target.display()))
}

fn unique() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
}

#[cfg(unix)]
fn create_private(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
}

#[cfg(not(unix))]
fn create_private(path: &Path) -> std::io::Result<fs::File> {
    fs::OpenOptions::new().write(true).create_new(true).open(path)
}

/// Deletes `directory` when it exists and is empty.
pub fn delete_empty(directory: Option<&Path>) -> Result<(), String> {
    let Some(directory) = directory.filter(|dir| dir.is_dir()) else { return Ok(()) };
    let empty = fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?.next().is_none();
    if empty {
        best_effort("empty-directory-removal-failed", fs::remove_dir(directory));
    }
    Ok(())
}

/// Ward-owned files an earlier version wrote: their whole name matches `name` and their content
/// `marker`; a file with the same name and other content is the user's.
pub struct LegacyFiles {
    pub directory: PathBuf,
    pub name: StdBuiltin,
    pub marker: StdBuiltin,
}

impl LegacyFiles {
    /// The files Ward owns today, in name order.
    pub fn owned(&self) -> Result<Vec<PathBuf>, String> {
        if !self.directory.is_dir() {
            return Ok(Vec::new());
        }
        let mut candidates: Vec<PathBuf> = fs::read_dir(&self.directory)
            .map_err(|error| format!("{}: {error}", self.directory.display()))?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.file_name().is_some_and(|name| self.name.is_match(&name.to_string_lossy())))
            .collect();
        candidates.sort();
        let mut owned = Vec::new();
        for candidate in candidates {
            if self.marker.is_match(&read(&candidate)?) {
                owned.push(candidate);
            }
        }
        Ok(owned)
    }

    /// The removals a refresh or removal of the integration would make.
    pub fn plan(&self) -> Result<Vec<PlannedFileChange>, String> {
        Ok(self.owned()?.into_iter().map(|file| PlannedFileChange::new(file, FileAction::Remove)).collect())
    }

    /// Deletes the owned files and returns them.
    pub fn delete(&self) -> Result<Vec<PathBuf>, String> {
        let owned = self.owned()?;
        for file in &owned {
            delete(file)?;
        }
        Ok(owned)
    }
}

/// A whole-name pattern for `pattern`; the patterns are fixed in the code, and one that fails to compile matches nothing.
pub fn whole(pattern: &str) -> StdBuiltin {
    StdBuiltin::new(&format!("^(?:{pattern})$"))
}

/// A pattern that finds `pattern` anywhere.
pub fn anywhere(pattern: &str) -> StdBuiltin {
    StdBuiltin::new(pattern)
}

/// The content of files before a change, to restore them when the change fails.
pub struct Snapshot(Vec<(PathBuf, Option<String>)>);

impl Snapshot {
    pub fn capture(paths: &[PathBuf]) -> Result<Snapshot, String> {
        let mut files = Vec::new();
        for path in paths {
            files.push((path.clone(), if path.exists() { Some(read(path)?) } else { None }));
        }
        Ok(Snapshot(files))
    }

    pub fn rollback(&self) {
        for (path, content) in &self.0 {
            // A failed restore leaves the file as the failed change left it; the change's error is reported.
            let _ = match content {
                None => fs::remove_file(path).or(Ok(())),
                Some(text) => path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(path, text)),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-artifacts-{label}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writes_refreshes_and_removes_only_owned_files() {
        let root = dir("own");
        let file = root.join("a/b.txt");
        assert_eq!(decide(&file, "m", "x m").unwrap(), FileAction::Create);
        assert_eq!(install_or_refresh(&file, "m", "x m", "made").unwrap().status, IntegrationStatus::Changed);
        assert_eq!(install_or_refresh(&file, "m", "x m", "made").unwrap().message, PRESENT);
        assert_eq!(decide(&file, "m", "y m").unwrap(), FileAction::Modify);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        fs::write(&file, "user").unwrap();
        assert_eq!(decide(&file, "m", "x").unwrap(), FileAction::Conflict);
        assert_eq!(install_or_refresh(&file, "m", "x", "made").unwrap().message, PRESERVED);
        assert_eq!(remove(&file, "m", "gone").unwrap().status, IntegrationStatus::Conflict);
        assert!(preflight(&file, "m").unwrap().is_some());
        fs::write(&file, "m").unwrap();
        assert_eq!(remove(&file, "m", "gone").unwrap().status, IntegrationStatus::Removed);
        assert_eq!(remove(&file, "m", "gone").unwrap().status, IntegrationStatus::NotFound);
        delete_empty(file.parent()).unwrap();
        assert!(!root.join("a").exists());
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn combines_results_and_finds_legacy_files() {
        let root = dir("legacy");
        let changed = IntegrationResult::new(IntegrationStatus::Changed, Vec::new(), "");
        let present = IntegrationResult::new(IntegrationStatus::AlreadyPresent, Vec::new(), "");
        assert_eq!(combine(vec![(root.join("x"), present.clone())], "p", "c").message, "p");
        assert_eq!(combine(vec![(root.join("x"), changed), (root.join("y"), present)], "p", "c").changed, vec![display(&root.join("x"))]);
        fs::write(root.join("ward-pre-guard"), "ward-owned: pre-guard v1").unwrap();
        fs::write(root.join("ward-own-guard"), "mine").unwrap();
        let legacy = LegacyFiles { directory: root.clone(), name: whole("ward-[a-z]+-guard"), marker: anywhere("ward-owned: [a-z]+-guard v1") };
        assert_eq!(legacy.plan().unwrap().len(), 1);
        let snapshot = Snapshot::capture(&[root.join("ward-pre-guard"), root.join("new")]).unwrap();
        assert_eq!(legacy.delete().unwrap(), vec![root.join("ward-pre-guard")]);
        fs::write(root.join("new"), "x").unwrap();
        snapshot.rollback();
        assert!(root.join("ward-pre-guard").exists() && !root.join("new").exists());
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }
}
