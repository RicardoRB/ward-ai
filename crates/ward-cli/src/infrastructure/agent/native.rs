//! What every native harness integration shares: a configuration file that registers the hook, a
//! wrapper script that runs `ward hook native`, their ownership-safe installation, and the prompt
//! events of the harnesses that have one.

use super::artifacts::{self, display, LegacyFiles, Snapshot};
use crate::application::agent::{AgentIntegration, NativeHookProtocol};
use crate::domain::agent::{Capability, HealthStatus, IntegrationHealth, IntegrationRequest, IntegrationResult, IntegrationStatus, NativeHookInput, NativeHookOutcome, PlannedFileChange};
use crate::domain::paths;
use crate::domain::prompt::PromptInput;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// A native harness: its id, generated files and capabilities. `hook_file` is empty when the
/// harness needs only its configuration file; `legacy_files` were written by an earlier version.
pub struct Definition {
    pub id: &'static str,
    pub config_file: &'static str,
    pub hook_file: &'static str,
    pub capabilities: &'static [Capability],
    pub legacy_files: &'static [&'static str],
}

/// The protocol and file contents of one harness; [`Native`] adds the lifecycle.
pub trait Harness {
    fn definition(&self) -> &'static Definition;

    /// The configuration that registers the hook, with the prompt hook when `prompts`.
    fn config_content(&self, prompts: bool) -> String;

    fn hook_content(&self) -> String {
        wrapper(self.definition().id, self.definition().hook_file)
    }

    /// The harness-neutral event of a decoded payload; `None` when it cannot be read.
    fn input(&self, payload: &Value) -> Option<NativeHookInput>;

    fn turn_ends(&self, input: &NativeHookInput) -> bool;

    fn serialize(&self, outcome: &NativeHookOutcome) -> String;

    fn post_edit_feedback(&self, _findings: &str) -> Option<String> {
        None
    }

    fn denies_with_exit_status(&self) -> bool {
        false
    }
}

/// A native harness integration with its shared lifecycle.
pub struct Native<H>(pub H);

/// The ownership marker written into a harness's generated files.
pub fn marker(id: &str) -> String {
    format!("ward-owned: {id}-native-hooks v1")
}

/// `value` as a JSON string literal, escaping quotes, backslashes and control characters.
pub fn quote(value: &str) -> String {
    let mut json = String::with_capacity(value.len() + 2);
    json.push('"');
    for character in value.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            control if u32::from(control) < 0x20 => json.push_str(&format!("\\u{:04x}", u32::from(control))),
            other => json.push(other),
        }
    }
    json.push('"');
    json
}

/// The hook wrapper; native registrations call it with `post`, which runs the quality check.
pub fn wrapper(id: &str, hook_file: &str) -> String {
    let up = "/..".repeat(hook_file.matches('/').count());
    format!(
        "#!/bin/sh\n# {}\n# Native event adapter for {id}. Usage: ward.sh post, with the event JSON on stdin.\n# Hooks may run in a subdirectory, so Ward always checks the project this file is in.\ncd \"$(dirname \"$0\"){up}\" || exit 2\ncase \"$1\" in\n  post) exec ward hook native --agent {id} --event-stdin ;;\n  *) echo \"Ward hook wrapper: expected post.\" >&2; exit 2 ;;\nesac\n",
        marker(id)
    )
}

/// The generic `{"decision":"deny"}` response of several harnesses.
pub fn generic_denial(reason: &str) -> String {
    format!("{{\"decision\":\"deny\",\"reason\":{}}}", quote(reason))
}

/// The `{"decision":"block"}` response that continues a turn.
pub fn block(reason: &str) -> String {
    format!("{{\"decision\":\"block\",\"reason\":{}}}", quote(reason))
}

/// A string field of a JSON object; absent, null or another type is `None`.
pub fn text(value: &Value, name: &str) -> Option<String> {
    value.get(name).and_then(Value::as_str).map(str::to_owned)
}

/// A boolean field of a JSON object that is exactly `true`.
pub fn flag(value: &Value, name: &str) -> bool {
    value.get(name).and_then(Value::as_bool) == Some(true)
}

/// The prompt events of the harnesses that have one, read from the vendors' hook documentation.
fn prompt_events(agent: &str) -> &'static [&'static str] {
    match agent {
        "codex" | "factory-droid" => &["UserPromptSubmit"],
        "gemini" => &["BeforeAgent"],
        "cursor" => &["beforeSubmitPrompt"],
        _ => &[],
    }
}

/// The prompt of a payload whose event is the prompt event of `agent`, with its attached files.
pub fn parse_prompt(agent: &str, payload: &str) -> Option<PromptInput> {
    let value: Value = serde_json::from_str(payload).ok()?;
    let prompt = text(&value, "prompt")?;
    let event = text(&value, "hook_event_name");
    if !event.is_some_and(|event| prompt_events(agent).contains(&event.as_str())) {
        return None;
    }
    let files = value
        .get("attachments")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|attachment| text(attachment, "file_path"))
        .filter(|path| !path.trim().is_empty())
        .collect();
    Some(PromptInput { message: prompt, files })
}

/// The response that rejects a prompt for `reason` in the format of `agent`.
pub fn block_prompt(agent: &str, reason: &str) -> String {
    let quoted = quote(reason);
    match agent {
        "cursor" => format!("{{\"continue\":false,\"user_message\":{quoted}}}"),
        "gemini" => format!("{{\"decision\":\"deny\",\"reason\":{quoted}}}"),
        _ => format!("{{\"decision\":\"block\",\"reason\":{quoted}}}"),
    }
}

/// The files installing a harness under a root would write.
struct Plan {
    id: &'static str,
    config: PathBuf,
    hook: Option<PathBuf>,
    marker: String,
    config_content: String,
    hook_content: String,
    capabilities: &'static [Capability],
    legacy: Vec<PathBuf>,
}

impl Plan {
    fn files(&self) -> Vec<PathBuf> {
        let mut files = vec![self.config.clone()];
        files.extend(self.hook.clone());
        files
    }

    fn legacy(&self, path: &Path) -> LegacyFiles {
        LegacyFiles {
            directory: path.parent().map(Path::to_path_buf).unwrap_or_default(),
            name: artifacts::whole(&regex::escape(&path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())),
            marker: artifacts::anywhere(&regex::escape(&self.marker)),
        }
    }
}

impl<H: Harness> Native<H> {
    fn artifacts(&self, root: &Path, prompts: bool) -> Plan {
        let root = paths::normalize(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
        let definition = self.0.definition();
        let has_hook = !definition.hook_file.is_empty();
        Plan {
            id: definition.id,
            config: root.join(definition.config_file),
            hook: has_hook.then(|| root.join(definition.hook_file)),
            marker: marker(definition.id),
            config_content: self.0.config_content(prompts),
            hook_content: if has_hook { self.0.hook_content() } else { String::new() },
            capabilities: definition.capabilities,
            legacy: definition.legacy_files.iter().map(|file| root.join(file)).collect(),
        }
    }

    fn prompts(&self, request: &IntegrationRequest) -> bool {
        request.prompt_hook && self.supports_prompt_hook()
    }

    fn install(plan: &Plan) -> Result<IntegrationResult, String> {
        let mut results = vec![(plan.config.clone(), artifacts::install_or_refresh(&plan.config, &plan.marker, &plan.config_content, &format!("Updated Ward {} hooks.", plan.id))?)];
        if let Some(hook) = &plan.hook {
            results.push((hook.clone(), artifacts::install_or_refresh(hook, &plan.marker, &plan.hook_content, &format!("Updated Ward {} hook.", plan.id))?));
            if hook.exists() {
                artifacts::make_executable(hook)?;
            }
        }
        for legacy in &plan.legacy {
            for old in plan.legacy(legacy).delete()? {
                let removed = IntegrationResult::new(IntegrationStatus::Removed, vec![display(&old)], &format!("Removed the Ward-owned {} file of an earlier version.", plan.id));
                results.push((old, removed));
            }
        }
        let combined = artifacts::combine(results, &format!("Ward {} integration is already present.", plan.id), &format!("Created Ward {} native hook integration.", plan.id));
        Ok(combined.with_capabilities(plan.capabilities))
    }

    fn remove(plan: &Plan) -> Result<IntegrationResult, String> {
        let mut legacy_present = false;
        for legacy in &plan.legacy {
            legacy_present |= !plan.legacy(legacy).owned()?.is_empty();
        }
        if plan.files().iter().all(|file| !file.exists()) && !legacy_present {
            return Ok(IntegrationResult::new(IntegrationStatus::NotFound, Vec::new(), &format!("No Ward {} integration found.", plan.id)).with_capabilities(plan.capabilities));
        }
        let mut removed = Vec::new();
        for file in plan.files() {
            let result = artifacts::remove(&file, &plan.marker, "")?;
            if result.status == IntegrationStatus::Conflict {
                return Ok(result.with_capabilities(plan.capabilities));
            }
            removed.extend(result.changed);
        }
        for legacy in &plan.legacy {
            removed.extend(plan.legacy(legacy).delete()?.iter().map(|old| display(old)));
        }
        Ok(IntegrationResult::new(IntegrationStatus::Removed, removed, &format!("Removed Ward {} integration.", plan.id)).with_capabilities(plan.capabilities))
    }

    fn apply(plan: &Plan, request: &IntegrationRequest) -> Result<IntegrationResult, String> {
        for file in plan.files() {
            if let Some(conflict) = artifacts::preflight(&file, &plan.marker)? {
                return Ok(conflict.with_capabilities(plan.capabilities));
            }
        }
        if request.remove { Self::remove(plan) } else { Self::install(plan) }
    }
}

impl<H: Harness> AgentIntegration for Native<H> {
    fn id(&self) -> &'static str {
        self.0.definition().id
    }

    fn capabilities(&self) -> &'static [Capability] {
        self.0.definition().capabilities
    }

    /// Native harnesses read one hook configuration in the repository, which names no project, so
    /// every nested project shares it and Ward picks the projects from the edited files.
    fn installs_at_repository_root(&self) -> bool {
        true
    }

    fn integrate(&self, root: &Path, request: &IntegrationRequest) -> Result<IntegrationResult, String> {
        let plan = self.artifacts(root, self.prompts(request));
        let mut paths = plan.files();
        paths.extend(plan.legacy.iter().cloned());
        let snapshot = Snapshot::capture(&paths).map_err(|error| format!("Could not snapshot {} integration: {error}", plan.id))?;
        Self::apply(&plan, request).map_err(|error| {
            snapshot.rollback();
            format!("Could not update {} integration: {error}", plan.id)
        })
    }

    fn plan(&self, root: &Path, request: &IntegrationRequest) -> Result<Vec<PlannedFileChange>, String> {
        let plan = self.artifacts(root, self.prompts(request));
        let planned = || -> Result<Vec<PlannedFileChange>, String> {
            let mut changes = vec![PlannedFileChange::new(plan.config.clone(), artifacts::decide(&plan.config, &plan.marker, &plan.config_content)?)];
            if let Some(hook) = &plan.hook {
                changes.push(PlannedFileChange::new(hook.clone(), artifacts::decide(hook, &plan.marker, &plan.hook_content)?));
            }
            for legacy in &plan.legacy {
                changes.extend(plan.legacy(legacy).plan()?);
            }
            Ok(changes)
        };
        planned().map_err(|error| format!("Could not plan {} integration: {error}", plan.id))
    }

    fn installed(&self, root: &Path, _project_path: &str) -> bool {
        let plan = self.artifacts(root, false);
        artifacts::owned_or_not(&plan.config, &plan.marker) && plan.hook.as_ref().is_none_or(|hook| artifacts::owned_or_not(hook, &plan.marker))
    }

    fn health(&self, root: &Path, _project_path: &str) -> IntegrationHealth {
        let plan = self.artifacts(root, false);
        let files = plan.files();
        let existing = files.iter().filter(|file| file.exists()).count();
        let owned = files.iter().filter(|file| artifacts::owned_or_not(file, &plan.marker)).count();
        if existing == 0 {
            IntegrationHealth::new(HealthStatus::Missing, "Integration is not configured.")
        } else if owned != existing {
            IntegrationHealth::new(HealthStatus::Conflict, "User-owned integration content requires review.")
        } else if owned == files.len() {
            IntegrationHealth::new(HealthStatus::Installed, "Integration is installed.")
        } else {
            IntegrationHealth::new(HealthStatus::Partial, "Integration is partially installed; re-run integrate.")
        }
    }

    fn protocol(&self) -> Option<&dyn NativeHookProtocol> {
        Some(self)
    }
}

impl<H: Harness> NativeHookProtocol for Native<H> {
    fn parse(&self, payload: &str) -> Option<NativeHookInput> {
        let value: Value = serde_json::from_str(payload).ok()?;
        if value.is_null() {
            return Some(NativeHookInput::unreadable());
        }
        if !value.is_object() {
            return None;
        }
        self.0.input(&value)
    }

    fn turn_ends(&self, input: &NativeHookInput) -> bool {
        self.0.turn_ends(input)
    }

    fn serialize(&self, outcome: &NativeHookOutcome) -> String {
        self.0.serialize(outcome)
    }

    fn post_edit_feedback(&self, findings: &str) -> Option<String> {
        self.0.post_edit_feedback(findings)
    }

    fn parse_prompt(&self, payload: &str) -> Option<PromptInput> {
        parse_prompt(self.id(), payload)
    }

    fn block_prompt(&self, reason: &str) -> String {
        block_prompt(self.id(), reason)
    }

    fn denies_with_exit_status(&self) -> bool {
        self.0.denies_with_exit_status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_json_and_reads_prompt_events() {
        assert_eq!(quote("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
        let prompt = parse_prompt("cursor", r#"{"hook_event_name":"beforeSubmitPrompt","prompt":"hi","attachments":[{"file_path":"a.txt"},{"file_path":" "},{}]}"#).unwrap();
        assert_eq!(prompt, PromptInput { message: "hi".to_owned(), files: vec!["a.txt".to_owned()] });
        assert_eq!(parse_prompt("amp", r#"{"hook_event_name":"UserPromptSubmit","prompt":"hi"}"#), None);
        assert_eq!(parse_prompt("codex", r#"{"hook_event_name":"Stop","prompt":"hi"}"#), None);
        assert_eq!(parse_prompt("codex", "nope"), None);
        assert_eq!(block_prompt("gemini", "r"), generic_denial("r"));
        assert_eq!(block_prompt("cursor", "r"), "{\"continue\":false,\"user_message\":\"r\"}");
        assert_eq!(block_prompt("codex", "r"), block("r"));
    }
}
