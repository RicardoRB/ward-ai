//! The OpenCode integration: a command file and an edit/write plugin, both ownership-marked.

use super::artifacts::{self, display, LegacyFiles};
use crate::application::agent::AgentIntegration;
use crate::domain::agent::{Capability, FileAction, IntegrationRequest, IntegrationResult, IntegrationStatus, PlannedFileChange};
use crate::domain::paths;
use crate::domain::project::slug;
use std::path::{Path, PathBuf};

pub const MARKER: &str = "<!-- ward-owned: opencode-quality-check v1 -->";
pub const PLUGIN_MARKER: &str = "ward-owned: opencode-edit-write v1";
const COMMAND_FILE: &str = ".opencode/commands/ward-check";
const PLUGIN_FILE: &str = ".opencode/plugins/ward-edit-write";
const PLUGINS_DIRECTORY: &str = ".opencode/plugins";
const UPDATED: &str = "Updated Ward OpenCode integration.";
const PLUGIN: &str = include_str!("../../../resources/agent/opencode-plugin.js.txt");
const CAPABILITIES: &[Capability] = &[Capability::PostEdit, Capability::Feedback];

fn command() -> String {
    format!("{MARKER}\n\nRun `ward check --format json --learn-after 3` and return the result.\n")
}

/// The files of one Ward project; a nested project, installed at the repository root, gets files
/// suffixed with its path slug whose plugin runs Ward from the project directory.
struct Files<'a> {
    project_path: &'a str,
}

impl Files<'_> {
    fn suffix(&self) -> String {
        if self.project_path.is_empty() { String::new() } else { format!("-{}", slug(self.project_path)) }
    }

    fn command_file(&self) -> String {
        format!("{COMMAND_FILE}{}.md", self.suffix())
    }

    fn plugin_file(&self) -> String {
        format!("{PLUGIN_FILE}{}.js", self.suffix())
    }

    fn legacy_guards(&self, root: &Path) -> LegacyFiles {
        LegacyFiles {
            directory: root.join(PLUGINS_DIRECTORY),
            name: artifacts::whole(&format!("ward-[a-z]+-guard{}", regex::escape(&format!("{}.js", self.suffix())))),
            marker: artifacts::anywhere("ward-owned: opencode-[a-z]+-guard v1"),
        }
    }

    fn command(&self) -> String {
        let template = command();
        if self.project_path.is_empty() { template } else { template.replace("`ward check --format", &format!("`ward check -C {} --format", self.project_path)) }
    }

    /// Runs Ward from the project, with edited paths made absolute against the session directory.
    fn plugin(&self) -> String {
        if self.project_path.is_empty() {
            return PLUGIN.to_owned();
        }
        let project = format!(
            "// Ward checks the project this repository-level plugin was installed for.\nconst PROJECT = join(dirname(fileURLToPath(import.meta.url)), \"..\", \"..\", \"{}\");\n",
            self.project_path.replace('\\', "\\\\").replace('"', "\\\"")
        );
        PLUGIN
            .replace("import { Plugin } from \"@opencode/plugin\";", "import { dirname, isAbsolute, join } from \"node:path\";\nimport { fileURLToPath } from \"node:url\";\nimport { Plugin } from \"@opencode/plugin\";")
            .replace("const EDIT_TOOLS", &format!("{project}const EDIT_TOOLS"))
            .replace("{ cwd: directory, ", "{ cwd: PROJECT, ")
            .replace("const paths = editedPaths(event.input, event.result);", "const paths = editedPaths(event.input, event.result).map((path) => (isAbsolute(path) ? path : join(directory, path)));")
            .replace("id: \"ward.edit-write\"", &format!("id: \"ward.edit-write.{}\"", slug(self.project_path)))
    }
}

#[derive(Default)]
pub struct OpenCode;

fn install(root: &Path, command: &Path, plugin: &Path, files: &Files) -> Result<IntegrationResult, String> {
    for (target, marker) in [(command, MARKER), (plugin, PLUGIN_MARKER)] {
        if let Some(conflict) = artifacts::preflight(target, marker)? {
            return Ok(conflict);
        }
    }
    let mut results = Vec::new();
    for (target, marker, content) in [(command, MARKER, files.command()), (plugin, PLUGIN_MARKER, files.plugin())] {
        let result = artifacts::install_or_refresh(target, marker, &content, UPDATED)?;
        if result.status == IntegrationStatus::Conflict {
            return Ok(result);
        }
        results.push((target.to_path_buf(), result));
    }
    for old in files.legacy_guards(root).delete()? {
        let removed = IntegrationResult::new(IntegrationStatus::Removed, vec![display(&old)], "Removed the Ward-owned guard plugin of an earlier version.");
        results.push((old, removed));
    }
    Ok(artifacts::combine(results, "Ward OpenCode integration is already present.", "Created Ward-owned OpenCode command and edit/write integration (or refreshed it)."))
}

fn remove(command: &Path, plugin: &Path, guards: &LegacyFiles) -> Result<IntegrationResult, String> {
    for (target, marker) in [(command, MARKER), (plugin, PLUGIN_MARKER)] {
        if let Some(conflict) = artifacts::preflight(target, marker)? {
            return Ok(conflict);
        }
    }
    if !command.exists() && !plugin.exists() && guards.owned()?.is_empty() {
        return Ok(IntegrationResult::new(IntegrationStatus::NotFound, Vec::new(), "No Ward OpenCode integration found."));
    }
    let mut removed = Vec::new();
    for target in [command, plugin] {
        if target.exists() {
            artifacts::delete(target)?;
            removed.push(display(target));
        }
    }
    removed.extend(guards.delete()?.iter().map(|file| display(file)));
    artifacts::delete_empty(plugin.parent())?;
    artifacts::delete_empty(command.parent())?;
    Ok(IntegrationResult::new(IntegrationStatus::Removed, removed, "Removed Ward-owned OpenCode integration."))
}

fn absolute(root: &Path) -> PathBuf {
    paths::normalize(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()))
}

impl AgentIntegration for OpenCode {
    fn id(&self) -> &'static str {
        "opencode"
    }

    fn capabilities(&self) -> &'static [Capability] {
        CAPABILITIES
    }

    fn installs_at_repository_root(&self) -> bool {
        true
    }

    fn integrate(&self, root: &Path, request: &IntegrationRequest) -> Result<IntegrationResult, String> {
        let root = absolute(root);
        let files = Files { project_path: &request.project_path };
        let command = root.join(files.command_file());
        let plugin = root.join(files.plugin_file());
        let result = if request.remove { remove(&command, &plugin, &files.legacy_guards(&root)) } else { install(&root, &command, &plugin, &files) };
        result.map_err(|error| format!("Could not update OpenCode integration: {error}"))
    }

    fn plan(&self, root: &Path, request: &IntegrationRequest) -> Result<Vec<PlannedFileChange>, String> {
        let root = absolute(root);
        let files = Files { project_path: &request.project_path };
        let planned = || -> Result<Vec<PlannedFileChange>, String> {
            let command = root.join(files.command_file());
            let plugin = root.join(files.plugin_file());
            let mut plan = vec![
                PlannedFileChange::new(command.clone(), artifacts::decide(&command, MARKER, &files.command())?),
                PlannedFileChange::new(plugin.clone(), artifacts::decide(&plugin, PLUGIN_MARKER, &files.plugin())?),
            ];
            if plan.iter().any(|change| change.action == FileAction::Conflict) {
                plan.retain(|change| change.action == FileAction::Conflict);
                return Ok(plan);
            }
            plan.extend(files.legacy_guards(&root).plan()?);
            Ok(plan)
        };
        planned().map_err(|error| format!("Could not plan OpenCode integration: {error}"))
    }

    fn installed(&self, root: &Path, project_path: &str) -> bool {
        let root = absolute(root);
        let files = Files { project_path };
        root.join(files.command_file()).is_file() && root.join(files.plugin_file()).is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn installs_refreshes_and_removes_nested_files() {
        let root = std::env::temp_dir().join(format!("ward-opencode-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        let request = IntegrationRequest::install().for_project("svc");
        assert_eq!(OpenCode.integrate(&root, &request).unwrap().status, IntegrationStatus::Changed);
        let plugin = fs::read_to_string(root.join(".opencode/plugins/ward-edit-write-svc.js")).unwrap();
        assert!(plugin.contains("cwd: PROJECT, ") && plugin.contains("id: \"ward.edit-write.svc\""));
        assert!(fs::read_to_string(root.join(".opencode/commands/ward-check-svc.md")).unwrap().contains("`ward check -C svc --format"));
        assert_eq!(OpenCode.integrate(&root, &request).unwrap().status, IntegrationStatus::AlreadyPresent);
        assert!(OpenCode.installed(&root, "svc"));
        let removal = IntegrationRequest::removal().for_project("svc");
        assert_eq!(OpenCode.integrate(&root, &removal).unwrap().status, IntegrationStatus::Removed);
        assert!(root.join(".opencode").is_dir() && !root.join(".opencode/plugins").exists());
        fs::create_dir_all(root.join(".opencode/commands")).unwrap();
        fs::write(root.join(".opencode/commands/ward-check.md"), "mine").unwrap();
        assert_eq!(OpenCode.integrate(&root, &IntegrationRequest::install()).unwrap().status, IntegrationStatus::Conflict);
        assert_eq!(OpenCode.plan(&root, &IntegrationRequest::install()).unwrap().len(), 1);
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }
}
