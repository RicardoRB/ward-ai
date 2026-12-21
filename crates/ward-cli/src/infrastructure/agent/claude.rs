//! The Claude Code integration: a hook script and its registrations merged into
//! `.claude/settings.json`, which keeps every setting and hook that is not Ward's.

use super::artifacts::{self, display, LegacyFiles};
use super::pretty::pretty;
use crate::application::agent::AgentIntegration;
use crate::domain::agent::{Capability, FileAction, IntegrationRequest, IntegrationResult, IntegrationStatus, PlannedFileChange, FULL};
use crate::domain::paths;
use crate::domain::project::slug;
use ward_analysis_engine::domain::regex::StdBuiltin;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const SETTINGS_MARKER: &str = "ward-owned: claude-code-edit-write v1";
pub const HOOK_MARKER: &str = "ward-owned: edit-write-guard v1";
const SETTINGS_FILE: &str = ".claude/settings.json";
const HOOK_FILE: &str = ".claude/hooks/ward-edit-write";
const HOOKS_DIRECTORY: &str = ".claude/hooks";
const PROJECT_DIR: &str = "${CLAUDE_PROJECT_DIR}/";
const UPDATED: &str = "Updated Ward Claude Code integration.";
const HOOKS: &str = "hooks";
const OWNERSHIP: &str = "wardOwnership";
const MANAGED_EVENTS: [&str; 4] = ["PostToolUse", "Stop", "PreToolUse", "UserPromptSubmit"];
const UNOWNED: &str = "Claude Code settings contain a Ward hook path without Ward ownership; resolve the conflict explicitly.";
const HOOK: &str = "#!/bin/sh\n# ward-owned: edit-write-guard v1\n# Claude Code passes the hook event JSON on stdin. Ward reads it to check the edited\n# file after edits and the project when the turn ends. Hooks run in the session's\n# current directory, so Ward is pointed at the project explicitly.\nexec ward hook claude-code --learn-after 3 --event-stdin -C \"${CLAUDE_PROJECT_DIR:-.}\"\n";

/// A settings file Ward must not change: the message says why.
struct Conflict(String);

type Settings<T> = Result<T, Conflict>;

fn conflict<T>(message: &str) -> Settings<T> {
    Err(Conflict(message.to_owned()))
}

/// The files and hook commands of one Ward project. A nested project, installed at the repository
/// root, gets files suffixed with its path slug whose scripts point Ward at the project.
struct Files {
    project_path: String,
}

impl Files {
    fn new(project_path: &str) -> Result<Files, String> {
        if project_path.contains(['\'', '\n', '\r']) {
            return Err(format!("Cannot install the Claude Code integration: the project path '{}' contains a quote or line break.", project_path.trim()));
        }
        Ok(Files { project_path: project_path.to_owned() })
    }

    fn suffix(&self) -> String {
        if self.project_path.is_empty() { String::new() } else { format!("-{}", slug(&self.project_path)) }
    }

    fn hook_file(&self) -> String {
        format!("{HOOK_FILE}{}", self.suffix())
    }

    /// Whether this project may replace the hook `command`: its own hook and the guard hooks of
    /// earlier versions.
    fn owns(&self, command: &str) -> bool {
        let current = if self.project_path.is_empty() { vec![HOOK_FILE.to_owned(), format!("{PROJECT_DIR}{HOOK_FILE}")] } else { vec![format!("{PROJECT_DIR}{}", self.hook_file())] };
        let prefix = if self.project_path.is_empty() { r"(\$\{CLAUDE_PROJECT_DIR}/)?" } else { r"\$\{CLAUDE_PROJECT_DIR}/" };
        let guard = artifacts::whole(&format!("{prefix}{}ward-[a-z]+-guard{}", regex::escape(&format!("{HOOKS_DIRECTORY}/")), regex::escape(&self.suffix())));
        current.iter().any(|known| known == command) || guard.is_match(command)
    }

    fn legacy_guards(&self, root: &Path) -> LegacyFiles {
        LegacyFiles {
            directory: root.join(HOOKS_DIRECTORY),
            name: artifacts::whole(&format!("ward-[a-z]+-guard{}", regex::escape(&self.suffix()))),
            marker: artifacts::anywhere("ward-owned: [a-z]+-guard v1"),
        }
    }

    /// The hook script; a nested project's changes to the repository root two levels up and
    /// passes the project path, so the session's start directory does not matter.
    fn script(&self) -> String {
        if self.project_path.is_empty() {
            return HOOK.to_owned();
        }
        HOOK.replace("exec ward ", "cd \"$(dirname \"$0\")/../..\" || exit 2\nexec ward ").replace("-C \"${CLAUDE_PROJECT_DIR:-.}\"", &format!("-C '{}'", self.project_path))
    }

    /// The hook registrations this project wants, the prompt event when asked for.
    fn desired(&self, prompts: bool) -> Map<String, Value> {
        let command = json!({ "type": "command", "command": format!("{PROJECT_DIR}{}", self.hook_file()), "args": [] });
        let mut hooks = Map::new();
        hooks.insert("PostToolUse".to_owned(), json!([{ "matcher": "^(Edit|Write|MultiEdit)$", "hooks": [command.clone()] }]));
        hooks.insert("Stop".to_owned(), json!([{ "hooks": [command.clone()] }]));
        if prompts {
            hooks.insert("UserPromptSubmit".to_owned(), json!([{ "hooks": [command] }]));
        }
        hooks
    }
}

/// Whether `command` is a hook of any Ward project: a root project's in either form, or a nested
/// project's suffixed one.
fn any_project(command: &str) -> bool {
    static NESTED: std::sync::OnceLock<StdBuiltin> = std::sync::OnceLock::new();
    let nested = NESTED.get_or_init(|| artifacts::whole(r"\$\{CLAUDE_PROJECT_DIR}/\.claude/hooks/ward-(edit-write|[a-z]+-guard)-[a-z0-9-]+"));
    Files { project_path: String::new() }.owns(command) || nested.is_match(command)
}

fn is_hook(value: &Value, commands: &dyn Fn(&str) -> bool) -> bool {
    value.get("command").and_then(Value::as_str).is_some_and(commands)
}

fn object(value: &Value) -> Settings<&Map<String, Value>> {
    value.as_object().map_or_else(|| conflict("Claude Code settings must contain JSON objects at the expected paths."), Ok)
}

fn has_registration(entry: &Map<String, Value>, commands: &dyn Fn(&str) -> bool) -> bool {
    entry.get(HOOKS).and_then(Value::as_array).is_some_and(|list| list.iter().any(|item| is_hook(item, commands)))
}

fn has_ward_registration(hooks: &Map<String, Value>, commands: &dyn Fn(&str) -> bool) -> Settings<bool> {
    for entries in hooks.values().filter_map(Value::as_array) {
        for entry in entries {
            if has_registration(object(entry)?, commands) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn without_ward_entries(entries: &[Value], owned: &dyn Fn(&str) -> bool) -> Settings<Vec<Value>> {
    let mut preserved = Vec::new();
    for entry in entries {
        let mapped = object(entry)?;
        match mapped.get(HOOKS).filter(|commands| !commands.is_null()) {
            None => preserved.push(entry.clone()),
            Some(Value::Array(list)) => {
                let remaining: Vec<Value> = list.iter().filter(|item| !is_hook(item, owned)).cloned().collect();
                if remaining.len() == list.len() {
                    preserved.push(entry.clone());
                } else if !remaining.is_empty() {
                    let mut copy = mapped.clone();
                    copy.insert(HOOKS.to_owned(), Value::Array(remaining));
                    preserved.push(Value::Object(copy));
                }
            }
            Some(_) => return conflict("Claude Code hook entries must contain a JSON array; existing settings were preserved."),
        }
    }
    Ok(preserved)
}

fn not_an_array(event: &str) -> String {
    format!("Claude Code settings hook event '{event}' must be a JSON array; existing settings were preserved.")
}

/// Replaces the hooks running `owned` commands with `desired`, where this project's entries were,
/// keeping all others.
fn merge_hooks(existing: &mut Map<String, Value>, desired: &Map<String, Value>, owned: &dyn Fn(&str) -> bool) -> Settings<()> {
    for event in MANAGED_EVENTS {
        let current: Vec<Value> = match existing.get(event).filter(|value| !value.is_null()) {
            None => Vec::new(),
            Some(Value::Array(list)) => list.clone(),
            Some(_) => return Err(Conflict(not_an_array(event))),
        };
        let mut preserved = without_ward_entries(&current, owned)?;
        let mut position = None;
        for (index, entry) in current.iter().enumerate() {
            if has_registration(object(entry)?, owned) {
                position = Some(without_ward_entries(&current[..index], owned)?.len());
                break;
            }
        }
        let wanted: Vec<Value> = desired.get(event).and_then(Value::as_array).into_iter().flatten().filter(|entry| entry.as_object().is_some_and(|map| has_registration(map, &any_project))).cloned().collect();
        let at = position.unwrap_or(preserved.len());
        preserved.splice(at..at, wanted);
        if preserved.is_empty() {
            existing.shift_remove(event);
        } else {
            existing.insert(event.to_owned(), Value::Array(preserved));
        }
    }
    Ok(())
}

fn remove_hooks(hooks: &mut Map<String, Value>, owned: &dyn Fn(&str) -> bool) -> Settings<()> {
    let events: Vec<String> = hooks.keys().cloned().collect();
    for event in events {
        let Some(Value::Array(entries)) = hooks.get(&event).cloned() else {
            if MANAGED_EVENTS.contains(&event.as_str()) {
                return Err(Conflict(not_an_array(&event)));
            }
            continue;
        };
        let preserved = without_ward_entries(&entries, owned)?;
        if preserved.is_empty() {
            hooks.shift_remove(&event);
        } else {
            hooks.insert(event, Value::Array(preserved));
        }
    }
    Ok(())
}

fn read_root(settings: &Path) -> Result<Settings<Map<String, Value>>, String> {
    if !settings.exists() {
        return Ok(Ok(Map::new()));
    }
    let text = artifacts::read(settings)?;
    Ok(match serde_json::from_str::<Value>(&text) {
        Err(_) => conflict("Existing Claude Code settings are invalid JSON."),
        Ok(value) => object(&value).cloned(),
    })
}

fn validate_ownership(root: &Map<String, Value>) -> Settings<()> {
    match root.get(OWNERSHIP).filter(|value| !value.is_null()) {
        Some(value) if value.as_str() != Some(SETTINGS_MARKER) => conflict("Existing Claude Code settings use the Ward ownership key; resolve the conflict explicitly."),
        _ => Ok(()),
    }
}

fn read_hooks(root: &Map<String, Value>) -> Settings<Map<String, Value>> {
    match root.get(HOOKS).filter(|value| !value.is_null()) {
        None => Ok(Map::new()),
        Some(Value::Object(hooks)) => Ok(hooks.clone()),
        Some(_) => conflict("Claude Code settings 'hooks' must be a JSON object; existing settings were preserved."),
    }
}

fn owned_by(root: &Map<String, Value>) -> bool {
    root.get(OWNERSHIP).is_some_and(|value| !value.is_null())
}

/// The settings with this project's hooks merged in, as they would be written.
fn merge(settings: &Path, files: &Files, prompts: bool) -> Result<Settings<String>, String> {
    let root = match read_root(settings)? {
        Ok(root) => root,
        Err(conflict) => return Ok(Err(conflict)),
    };
    Ok(merged(root, files, prompts))
}

fn merged(mut root: Map<String, Value>, files: &Files, prompts: bool) -> Settings<String> {
    validate_ownership(&root)?;
    let mut hooks = read_hooks(&root)?;
    if !owned_by(&root) && has_ward_registration(&hooks, &any_project)? {
        return conflict(UNOWNED);
    }
    root.insert(OWNERSHIP.to_owned(), Value::String(SETTINGS_MARKER.to_owned()));
    merge_hooks(&mut hooks, &files.desired(prompts), &|command| files.owns(command))?;
    root.insert(HOOKS.to_owned(), Value::Object(hooks));
    Ok(format!("{}\n", pretty(&Value::Object(root))))
}

/// The settings without this project's hooks; `None` when there is no file. The ownership key
/// goes only with the last Ward registration, since other Ward projects may share the file.
fn removed(settings: &Path, files: &Files) -> Result<Settings<Option<(String, bool)>>, String> {
    if !settings.exists() {
        return Ok(Ok(None));
    }
    let mut root = match read_root(settings)? {
        Ok(root) => root,
        Err(conflict) => return Ok(Err(conflict)),
    };
    let mut update = || -> Settings<(Map<String, Value>, bool)> {
        let ownership = root.get(OWNERSHIP).filter(|value| !value.is_null()).cloned();
        validate_ownership(&root)?;
        let configured = root.get(HOOKS).is_some_and(|value| !value.is_null());
        let mut hooks = read_hooks(&root)?;
        let own = has_ward_registration(&hooks, &|command| files.owns(command))?;
        if has_ward_registration(&hooks, &any_project)? && ownership.is_none() {
            return conflict(UNOWNED);
        }
        remove_hooks(&mut hooks, &|command| files.owns(command))?;
        if configured {
            root.insert(HOOKS.to_owned(), Value::Object(hooks.clone()));
        }
        let released = ownership.as_ref().and_then(Value::as_str) == Some(SETTINGS_MARKER) && !has_ward_registration(&hooks, &any_project)?;
        if released {
            root.shift_remove(OWNERSHIP);
        }
        Ok((root.clone(), own || released))
    };
    Ok(match update() {
        Err(conflict) => Err(conflict),
        Ok((_, false)) => Ok(Some((artifacts::read(settings)?, false))),
        Ok((root, true)) => Ok(Some((format!("{}\n", pretty(&Value::Object(root))), true))),
    })
}

fn settings_action(settings: &Path, content: &str) -> Result<FileAction, String> {
    if !settings.exists() {
        return Ok(FileAction::Create);
    }
    Ok(if artifacts::read(settings)? == content { FileAction::Unchanged } else { FileAction::Modify })
}

fn write_settings(settings: &Path, content: &str) -> Result<IntegrationResult, String> {
    if settings_action(settings, content)? == FileAction::Unchanged {
        return Ok(IntegrationResult::new(IntegrationStatus::AlreadyPresent, Vec::new(), artifacts::PRESENT));
    }
    if let Some(parent) = settings.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    fs::write(settings, content).map_err(|error| format!("{}: {error}", settings.display()))?;
    Ok(IntegrationResult::new(IntegrationStatus::Changed, vec![display(settings)], UPDATED))
}

fn conflict_result(settings: &Path, message: &str) -> IntegrationResult {
    IntegrationResult::new(IntegrationStatus::Conflict, vec![display(settings)], message)
}

#[derive(Default)]
pub struct ClaudeCode;

impl ClaudeCode {
    /// Installs every file after a full conflict preflight; a guard script of an earlier version
    /// is deleted after the settings that registered it are rewritten.
    fn install(root: &Path, files: &Files, prompts: bool) -> Result<IntegrationResult, String> {
        let settings = root.join(SETTINGS_FILE);
        let hook = root.join(files.hook_file());
        if let Some(conflict) = artifacts::preflight(&hook, HOOK_MARKER)? {
            return Ok(conflict);
        }
        let content = match merge(&settings, files, prompts)? {
            Ok(content) => content,
            Err(Conflict(message)) => return Ok(conflict_result(&settings, &message)),
        };
        let mut results = vec![(settings.clone(), write_settings(&settings, &content)?)];
        results.push((hook.clone(), artifacts::install_or_refresh(&hook, HOOK_MARKER, &files.script(), UPDATED)?));
        if hook.exists() {
            artifacts::make_executable(&hook)?;
        }
        for old in files.legacy_guards(root).delete()? {
            let removed = IntegrationResult::new(IntegrationStatus::Removed, vec![display(&old)], UPDATED);
            results.push((old, removed));
        }
        Ok(artifacts::combine(results, "Ward Claude Code integration is already present.", "Created Ward-owned Claude Code edit/write integration (or refreshed it)."))
    }

    fn remove(root: &Path, files: &Files) -> Result<IntegrationResult, String> {
        let settings = root.join(SETTINGS_FILE);
        let hook = root.join(files.hook_file());
        if let Some(conflict) = artifacts::preflight(&hook, HOOK_MARKER)? {
            return Ok(conflict);
        }
        let update = match removed(&settings, files)? {
            Ok(update) => update,
            Err(Conflict(message)) => return Ok(conflict_result(&settings, &message)),
        };
        let guards = files.legacy_guards(root);
        if update.is_none() && !hook.exists() && guards.owned()?.is_empty() {
            return Ok(IntegrationResult::new(IntegrationStatus::NotFound, Vec::new(), "No Ward Claude Code integration found."));
        }
        let mut gone = Vec::new();
        if let Some((content, true)) = &update {
            fs::write(&settings, content).map_err(|error| format!("{}: {error}", settings.display()))?;
            gone.push(display(&settings));
        }
        if hook.exists() {
            artifacts::delete(&hook)?;
            gone.push(display(&hook));
        }
        gone.extend(guards.delete()?.iter().map(|file| display(file)));
        artifacts::delete_empty(hook.parent())?;
        artifacts::delete_empty(settings.parent())?;
        Ok(IntegrationResult::new(IntegrationStatus::Removed, gone, "Removed Ward-owned Claude Code integration."))
    }
}

fn absolute(root: &Path) -> PathBuf {
    paths::normalize(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()))
}

impl AgentIntegration for ClaudeCode {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn capabilities(&self) -> &'static [Capability] {
        FULL
    }

    fn installs_at_repository_root(&self) -> bool {
        true
    }

    fn integrate(&self, root: &Path, request: &IntegrationRequest) -> Result<IntegrationResult, String> {
        let root = absolute(root);
        let files = Files::new(&request.project_path)?;
        let result = if request.remove { Self::remove(&root, &files) } else { Self::install(&root, &files, request.prompt_hook) };
        result.map_err(|error| format!("Could not update Claude Code integration: {error}"))
    }

    fn plan(&self, root: &Path, request: &IntegrationRequest) -> Result<Vec<PlannedFileChange>, String> {
        let root = absolute(root);
        let settings = root.join(SETTINGS_FILE);
        let files = match Files::new(&request.project_path) {
            Ok(files) => files,
            Err(unsafe_path) => return Ok(vec![PlannedFileChange { file: settings, action: FileAction::Conflict, details: vec![unsafe_path] }]),
        };
        let planned = || -> Result<Vec<PlannedFileChange>, String> {
            let hook_file = root.join(files.hook_file());
            let hook = PlannedFileChange::new(hook_file.clone(), artifacts::decide(&hook_file, HOOK_MARKER, &files.script())?);
            if hook.action == FileAction::Conflict {
                return Ok(vec![hook]);
            }
            let content = match merge(&settings, &files, request.prompt_hook)? {
                Ok(content) => content,
                Err(Conflict(message)) => return Ok(vec![PlannedFileChange { file: settings.clone(), action: FileAction::Conflict, details: vec![message] }]),
            };
            let mut plan = vec![PlannedFileChange::new(settings.clone(), settings_action(&settings, &content)?), hook];
            plan.extend(files.legacy_guards(&root).plan()?);
            Ok(plan)
        };
        planned().map_err(|error| format!("Could not plan Claude Code integration: {error}"))
    }

    fn installed(&self, root: &Path, project_path: &str) -> bool {
        let root = absolute(root);
        let Ok(files) = Files::new(project_path) else { return false };
        root.join(SETTINGS_FILE).is_file() && root.join(files.hook_file()).is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-claude-{label}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join(".claude")).unwrap();
        dir
    }

    #[test]
    fn merges_into_and_removes_from_user_settings() {
        let root = dir("merge");
        let settings = root.join(SETTINGS_FILE);
        fs::write(&settings, r#"{"x":{},"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"mine"}]}],"Other":5}}"#).unwrap();
        let installed = ClaudeCode.integrate(&root, &IntegrationRequest::install()).unwrap();
        assert_eq!(installed.status, IntegrationStatus::Changed);
        let text = fs::read_to_string(&settings).unwrap();
        assert!(text.contains("\"Other\" : 5,\n    \"PostToolUse\" : [") && text.ends_with("  \"wardOwnership\" : \"ward-owned: claude-code-edit-write v1\"\n}\n"), "{text}");
        assert_eq!(ClaudeCode.integrate(&root, &IntegrationRequest::install()).unwrap().status, IntegrationStatus::AlreadyPresent);
        assert!(ClaudeCode.installed(&root, ""));
        assert_eq!(ClaudeCode.plan(&root, &IntegrationRequest::install()).unwrap().iter().map(|change| change.action).collect::<Vec<_>>(), [FileAction::Unchanged, FileAction::Unchanged]);
        let removed = ClaudeCode.integrate(&root, &IntegrationRequest::removal()).unwrap();
        assert_eq!(removed.status, IntegrationStatus::Removed);
        assert_eq!(fs::read_to_string(&settings).unwrap(), "{\n  \"x\" : { },\n  \"hooks\" : {\n    \"PreToolUse\" : [\n      {\n        \"matcher\" : \"Bash\",\n        \"hooks\" : [\n          {\n            \"type\" : \"command\",\n            \"command\" : \"mine\"\n          }\n        ]\n      }\n    ],\n    \"Other\" : 5\n  }\n}\n");
        let again = ClaudeCode.integrate(&root, &IntegrationRequest::removal()).unwrap();
        assert_eq!((again.status, again.changed.len()), (IntegrationStatus::Removed, 0));
        fs::remove_file(&settings).unwrap();
        assert_eq!(ClaudeCode.integrate(&root, &IntegrationRequest::removal()).unwrap().status, IntegrationStatus::NotFound);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn nested_projects_get_their_own_hook_and_refuse_unsafe_paths() {
        let root = dir("nested");
        let request = IntegrationRequest { prompt_hook: true, ..IntegrationRequest::install() }.for_project("svc/Api");
        ClaudeCode.integrate(&root, &request).unwrap();
        let script = fs::read_to_string(root.join(".claude/hooks/ward-edit-write-svc-api")).unwrap();
        assert!(script.contains("cd \"$(dirname \"$0\")/../..\" || exit 2\nexec ward hook claude-code --learn-after 3 --event-stdin -C 'svc/Api'"));
        assert!(fs::read_to_string(root.join(SETTINGS_FILE)).unwrap().contains("\"UserPromptSubmit\""));
        let unsafe_path = IntegrationRequest::install().for_project("it's");
        assert!(ClaudeCode.integrate(&root, &unsafe_path).unwrap_err().contains("contains a quote or line break"));
        assert_eq!(ClaudeCode.plan(&root, &unsafe_path).unwrap()[0].action, FileAction::Conflict);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn conflicting_settings_are_preserved() {
        let root = dir("conflicts");
        let settings = root.join(SETTINGS_FILE);
        for (text, message) in [
            ("[", "Existing Claude Code settings are invalid JSON."),
            ("[]", "Claude Code settings must contain JSON objects at the expected paths."),
            (r#"{"wardOwnership":"other"}"#, "Existing Claude Code settings use the Ward ownership key; resolve the conflict explicitly."),
            (r#"{"hooks":[]}"#, "Claude Code settings 'hooks' must be a JSON object; existing settings were preserved."),
            (r#"{"hooks":{"Stop":{}}}"#, "Claude Code settings hook event 'Stop' must be a JSON array; existing settings were preserved."),
            (r#"{"hooks":{"Stop":[{"hooks":{}}]}}"#, "Claude Code hook entries must contain a JSON array; existing settings were preserved."),
            (r#"{"hooks":{"Stop":[{"hooks":[{"command":".claude/hooks/ward-edit-write"}]}]}}"#, UNOWNED),
        ] {
            fs::write(&settings, text).unwrap();
            let result = ClaudeCode.integrate(&root, &IntegrationRequest::install()).unwrap();
            assert_eq!((result.status, result.message.as_str()), (IntegrationStatus::Conflict, message), "{text}");
            assert_eq!(fs::read_to_string(&settings).unwrap(), text);
        }
        fs::write(&settings, r#"{"hooks":{"Stop":[{"hooks":[{"command":".claude/hooks/ward-edit-write"}]}]}}"#).unwrap();
        assert_eq!(ClaudeCode.integrate(&root, &IntegrationRequest::removal()).unwrap().message, UNOWNED);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }
}
