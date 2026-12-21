//! The quality hooks in the directory Git runs (`git rev-parse --git-path hooks`) or in a shared
//! folder, and the `core.hooksPath` that points a clone at that folder.

use crate::infrastructure::best_effort::best_effort;
use crate::domain::agent::{FileAction, IntegrationResult, IntegrationStatus, PlannedFileChange};
use crate::domain::init::hooks::{HookChange, HookPlacement, HookSection, HookSnapshot, QualityHooks};
use crate::domain::process::CommandExecutor;
use crate::domain::project::Project;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const PROFILES: [&str; 2] = ["pre-commit", "pre-push"];

pub struct GitQualityHooks {
    executor: Rc<dyn CommandExecutor>,
}

impl GitQualityHooks {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> GitQualityHooks {
        GitQualityHooks { executor }
    }

    fn git(&self, root: &Path, arguments: &[&str]) -> (bool, String) {
        let command: Vec<String> = std::iter::once("git").chain(arguments.iter().copied()).map(str::to_owned).collect();
        let result = self.executor.execute(&command, root);
        (result.exit_code == 0, result.stdout.trim().to_owned())
    }

    /// Where Git runs hooks; `.git/hooks` of the repository when Git gives no single path.
    fn hooks_directory(&self, project: &Project) -> PathBuf {
        let (succeeded, answer) = self.git(&project.root, &["rev-parse", "--git-path", "hooks"]);
        if !succeeded || answer.is_empty() || answer.contains('\n') {
            log::info!("event=git-hooks-directory source=fallback");
            return project.repository_root.join(".git/hooks");
        }
        log::info!("event=git-hooks-directory source=git");
        normalize(&project.root.join(answer))
    }

    fn paths(&self, project: &Project, placement: &HookPlacement) -> Vec<PathBuf> {
        let hooks = match &placement.shared_folder {
            Some(folder) => project.repository_root.join(folder),
            None => self.hooks_directory(project),
        };
        PROFILES.iter().map(|profile| hooks.join(profile)).collect()
    }

    fn point_hooks_path(&self, project: &Project, placement: &HookPlacement, changed: &mut Vec<String>) -> Result<Option<(PathBuf, Option<String>)>, String> {
        let Some(folder) = placement.shared_folder.as_deref().filter(|_| placement.set_hooks_path) else { return Ok(None) };
        let previous = self.hooks_path(project);
        if previous.as_deref() == Some(folder) {
            return Ok(None);
        }
        let result = self.executor.execute(&["git", "config", "--local", "core.hooksPath", folder].map(str::to_owned), &project.root);
        if result.exit_code != 0 {
            return Err(format!("Could not set core.hooksPath: git exited with {}", result.exit_code));
        }
        log::info!("event=git-hooks-path action=set");
        changed.push("core.hooksPath".to_owned());
        Ok(Some((project.root.clone(), previous)))
    }
}

/// The path with `.` and `..` resolved by name, as `Path.normalize` does.
fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn snapshot(path: &Path) -> HookSnapshot {
    HookSnapshot { path: path.to_path_buf(), content: fs::read_to_string(path).ok(), executable: executable(path) }
}

#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(path: &Path) -> bool {
    path.exists()
}

#[cfg(unix)]
fn set_executable(path: &Path, on: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if on { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|error| format!("Could not update quality hooks: {error}"))
}

#[cfg(not(unix))]
fn set_executable(_path: &Path, _on: bool) -> Result<(), String> {
    Ok(())
}

fn write_hook(path: &Path, content: &str, changed: &mut Vec<String>) -> Result<(), String> {
    if path.exists() && read(path) == content {
        return Ok(());
    }
    let failed = |error: std::io::Error| format!("Could not update quality hooks: {error}");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    fs::write(path, content).map_err(failed)?;
    set_executable(path, true)?;
    changed.push(path.display().to_string());
    Ok(())
}

impl QualityHooks for GitQualityHooks {
    fn plan(&self, project: &Project, placement: &HookPlacement) -> Vec<PlannedFileChange> {
        let paths = self.paths(project, placement);
        let section = match HookSection::new(&project.project_path()) {
            Ok(section) => section,
            Err(message) => return paths.into_iter().map(|file| PlannedFileChange { file, action: FileAction::Conflict, details: vec![message.clone()] }).collect(),
        };
        paths
            .into_iter()
            .zip(PROFILES)
            .map(|(file, profile)| {
                let original = read(&file);
                if let Err(message) = section.reject_malformed(&file, &original) {
                    return PlannedFileChange { file, action: FileAction::Conflict, details: vec![message] };
                }
                let detail = vec![format!("Ward {profile} section")];
                match (file.exists(), section.update(&original, profile) == original) {
                    (false, _) => PlannedFileChange { file, action: FileAction::Create, details: detail },
                    (true, true) => PlannedFileChange { file, action: FileAction::Unchanged, details: Vec::new() },
                    (true, false) => PlannedFileChange { file, action: FileAction::Modify, details: detail },
                }
            })
            .collect()
    }

    fn apply(&self, project: &Project, placement: &HookPlacement) -> Result<HookChange, String> {
        let section = HookSection::new(&project.project_path())?;
        let paths = self.paths(project, placement);
        let originals: Vec<String> = paths.iter().map(|path| read(path)).collect();
        for (path, original) in paths.iter().zip(&originals) {
            section.reject_malformed(path, original)?;
        }
        let snapshots = paths.iter().map(|path| snapshot(path)).collect();
        let mut changed = Vec::new();
        for ((path, original), profile) in paths.iter().zip(&originals).zip(PROFILES) {
            write_hook(path, &section.update(original, profile), &mut changed)?;
        }
        let hooks_path = self.point_hooks_path(project, placement, &mut changed)?;
        let result = if changed.is_empty() { IntegrationResult::new(IntegrationStatus::AlreadyPresent, Vec::new(), "Ward quality hooks are already present.") } else { IntegrationResult::new(IntegrationStatus::Changed, changed, "Installed Ward quality hooks.") };
        Ok(HookChange { result, snapshots, hooks_path })
    }

    fn remove(&self, project: &Project, dry_run: bool) -> Result<IntegrationResult, String> {
        let section = HookSection::new(&project.project_path())?;
        let mut changed = Vec::new();
        for path in self.paths(project, &HookPlacement::default()).into_iter().filter(|path| path.exists()) {
            let content = read(&path);
            section.reject_malformed(&path, &content)?;
            if !section.contained_in(&content) {
                continue;
            }
            if !dry_run {
                let remaining = section.remove_from(&content);
                let failed = |error: std::io::Error| format!("Could not remove quality hooks: {error}");
                if remaining.trim().is_empty() || ["#!/bin/sh", "#!/bin/bash"].contains(&remaining.trim()) {
                    fs::remove_file(&path).map_err(failed)?;
                } else {
                    fs::write(&path, remaining).map_err(failed)?;
                }
            }
            changed.push(path.display().to_string());
        }
        Ok(if changed.is_empty() {
            IntegrationResult::new(IntegrationStatus::NotFound, Vec::new(), "Ward quality hooks not found.")
        } else {
            IntegrationResult::new(IntegrationStatus::Removed, changed, if dry_run { "Would remove Ward quality hooks." } else { "Removed Ward quality hooks." })
        })
    }

    fn hooks_path(&self, project: &Project) -> Option<String> {
        let (succeeded, value) = self.git(&project.root, &["config", "--local", "--get", "core.hooksPath"]);
        (succeeded && !value.is_empty()).then_some(value)
    }

    fn rollback(&self, change: &HookChange) {
        if let Some((root, previous)) = &change.hooks_path {
            let (configured, _) = match previous {
                Some(value) => self.git(root, &["config", "--local", "core.hooksPath", value]),
                None => self.git(root, &["config", "--local", "--unset", "core.hooksPath"]),
            };
            if !configured {
                log::debug!("event=git-hooks-path action=restore status=failed");
            }
            log::info!("event=git-hooks-path action=restore");
        }
        for snapshot in &change.snapshots {
            match &snapshot.content {
                None => {
                    best_effort("hook-restore-failed", fs::remove_file(&snapshot.path));
                }
                Some(content) => {
                    if let Some(parent) = snapshot.path.parent() {
                        best_effort("hook-restore-failed", fs::create_dir_all(parent));
                    }
                    best_effort("hook-restore-failed", fs::write(&snapshot.path, content));
                    best_effort("hook-restore-failed", set_executable(&snapshot.path, snapshot.executable));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use std::cell::RefCell;
    use std::time::Duration;

    #[derive(Default)]
    struct RecordingGit {
        commands: RefCell<Vec<Vec<String>>>,
    }

    impl CommandExecutor for RecordingGit {
        fn execute(&self, command: &[String], _working_directory: &Path) -> CommandResult {
            self.commands.borrow_mut().push(command.to_vec());
            CommandResult::finished(0, "", "", Duration::ZERO)
        }
    }

    fn change(snapshots: Vec<HookSnapshot>, hooks_path: Option<(PathBuf, Option<String>)>) -> HookChange {
        HookChange { result: IntegrationResult::new(IntegrationStatus::Changed, Vec::new(), ""), snapshots, hooks_path }
    }

    #[test]
    fn a_rollback_restores_the_hooks_path_and_each_hook_file() {
        let root = std::env::temp_dir().join(format!("ward-hooks-rollback-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).expect("root");
        let created = root.join("created");
        fs::write(&created, "new").expect("created");
        let restored = root.join("nested/restored");
        let executor = Rc::new(RecordingGit::default());
        let hooks = GitQualityHooks::new(executor.clone());
        let snapshots = vec![
            HookSnapshot { path: created.clone(), content: None, executable: false },
            HookSnapshot { path: restored.clone(), content: Some("old".to_owned()), executable: true },
        ];
        hooks.rollback(&change(snapshots.clone(), Some((root.clone(), Some("shared".to_owned())))));
        hooks.rollback(&change(Vec::new(), Some((root.clone(), None))));
        assert!(!created.exists());
        assert_eq!(fs::read_to_string(&restored).expect("restored"), "old");
        let commands = executor.commands.borrow();
        assert_eq!(commands[0][1..], ["config", "--local", "core.hooksPath", "shared"]);
        assert_eq!(commands[1][1..], ["config", "--local", "--unset", "core.hooksPath"]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }
}
