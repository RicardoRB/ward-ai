//! Coding-agent integrations: what installing one asks for and reports, the agents Ward supports,
//! and the harness-neutral events and outcomes of their native hooks.

use std::path::PathBuf;

/// What an installed integration enforces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    PostEdit,
    TurnEnd,
    Feedback,
}

impl Capability {
    /// The constant name 0.12.x prints.
    pub fn name(self) -> &'static str {
        match self {
            Capability::PostEdit => "POST_EDIT",
            Capability::TurnEnd => "TURN_END",
            Capability::Feedback => "FEEDBACK",
        }
    }
}

/// The three capabilities of a harness that reaches the agent after edits and at turn end.
pub const FULL: &[Capability] = &[Capability::PostEdit, Capability::TurnEnd, Capability::Feedback];

/// What an integration run should do. `project_path` is the `/`-separated path of the Ward
/// project below the install root, empty when the install root is the project root.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntegrationRequest {
    pub remove: bool,
    pub project_path: String,
    pub prompt_hook: bool,
}

impl IntegrationRequest {
    pub fn install() -> IntegrationRequest {
        IntegrationRequest::default()
    }

    pub fn removal() -> IntegrationRequest {
        IntegrationRequest { remove: true, ..IntegrationRequest::default() }
    }

    /// This request for the Ward project at `path` below the install root.
    pub fn for_project(&self, path: &str) -> IntegrationRequest {
        IntegrationRequest { project_path: path.to_owned(), ..self.clone() }
    }
}

/// What an integration run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrationStatus {
    Changed,
    AlreadyPresent,
    Removed,
    Conflict,
    NotFound,
}

impl IntegrationStatus {
    pub fn name(self) -> &'static str {
        match self {
            IntegrationStatus::Changed => "CHANGED",
            IntegrationStatus::AlreadyPresent => "ALREADY_PRESENT",
            IntegrationStatus::Removed => "REMOVED",
            IntegrationStatus::Conflict => "CONFLICT",
            IntegrationStatus::NotFound => "NOT_FOUND",
        }
    }
}

/// The outcome of installing or removing an integration: the files written or removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationResult {
    pub status: IntegrationStatus,
    pub changed: Vec<String>,
    pub message: String,
    pub capabilities: Vec<Capability>,
}

impl IntegrationResult {
    pub fn new(status: IntegrationStatus, changed: Vec<String>, message: &str) -> IntegrationResult {
        IntegrationResult { status, changed, message: message.to_owned(), capabilities: Vec::new() }
    }

    pub fn with_capabilities(self, capabilities: &[Capability]) -> IntegrationResult {
        IntegrationResult { capabilities: capabilities.to_vec(), ..self }
    }
}

/// Whether an integration is installed, missing, partly installed, or blocked by user files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    Installed,
    Missing,
    Partial,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrationHealth {
    pub status: HealthStatus,
    pub message: String,
}

impl IntegrationHealth {
    pub fn new(status: HealthStatus, message: &str) -> IntegrationHealth {
        IntegrationHealth { status, message: message.to_owned() }
    }

    /// Installed or not configured, from whether the files are there.
    pub fn of(installed: bool) -> IntegrationHealth {
        if installed {
            IntegrationHealth::new(HealthStatus::Installed, "Integration is installed.")
        } else {
            IntegrationHealth::new(HealthStatus::Missing, "Integration is not configured.")
        }
    }
}

/// What initialization would do with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Create,
    Modify,
    Remove,
    Unchanged,
    PreserveUserOwned,
    Conflict,
}

impl FileAction {
    /// Whether applying the plan changes the file on disk.
    pub fn writes(self) -> bool {
        matches!(self, FileAction::Create | FileAction::Modify | FileAction::Remove)
    }
}

/// One file a plan would touch, with the reasons behind a conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFileChange {
    pub file: PathBuf,
    pub action: FileAction,
    pub details: Vec<String>,
}

impl PlannedFileChange {
    pub fn new(file: PathBuf, action: FileAction) -> PlannedFileChange {
        PlannedFileChange { file, action, details: Vec::new() }
    }
}

/// The agents with a hook event that fires on a prompt and can reject it.
pub const PROMPT_HOOK_IDS: &[&str] = &["claude-code", "codex", "cursor", "gemini", "factory-droid"];

/// Every supported agent, `(id, label)`, in menu order.
pub const AGENTS: &[(&str, &str)] = &[
    ("opencode", "OpenCode"),
    ("claude-code", "Claude Code"),
    ("codex", "OpenAI Codex CLI"),
    ("cursor", "Cursor"),
    ("copilot", "GitHub Copilot CLI"),
    ("gemini", "Gemini CLI"),
    ("windsurf", "Windsurf"),
    ("cline", "Cline"),
    ("factory-droid", "Factory Droid"),
    ("amp", "Amp"),
    ("junie", "Junie CLI"),
];

/// The supported agent ids, in menu order.
pub fn agent_ids() -> Vec<&'static str> {
    AGENTS.iter().map(|(id, _)| *id).collect()
}

/// The supported agent ids as a comma-separated list for messages.
pub fn agent_ids_text() -> String {
    agent_ids().join(", ")
}

/// The agents in `ids` that have no prompt hook, in the order given.
pub fn without_prompt_hook(ids: &[String]) -> Vec<String> {
    ids.iter().filter(|id| agent_ids().contains(&id.as_str()) && !PROMPT_HOOK_IDS.contains(&id.as_str())).cloned().collect()
}

/// Harness-neutral event data of a native hook payload. `continued` marks a turn end the harness
/// is already continuing because of an earlier hook decision.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NativeHookInput {
    pub event_name: Option<String>,
    pub tool_name: Option<String>,
    pub working_directory: String,
    pub path: Option<String>,
    pub command: Option<String>,
    pub patch: Option<String>,
    pub skill: Option<String>,
    pub unreadable: bool,
    pub continued: bool,
}

impl NativeHookInput {
    /// An event whose payload could not be parsed.
    pub fn unreadable() -> NativeHookInput {
        NativeHookInput { unreadable: true, ..NativeHookInput::default() }
    }

    /// Whether the event has one of `names`; an event without a name never matches.
    pub fn event_in(&self, names: &[&str]) -> bool {
        self.event_name.as_deref().is_some_and(|name| names.contains(&name))
    }
}

/// How the harness should continue after the hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeHookOutcome {
    Allow,
    Deny(String),
    Feedback(String),
    Error(String),
}

/// How a patch affects a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchKind {
    Write,
    Delete,
    MoveFrom,
    MoveTo,
}

/// A path a patch affects, exactly as the patch named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchTarget {
    pub path: String,
    pub kind: PatchKind,
}

const ADD: &str = "*** Add File:";
const UPDATE: &str = "*** Update File:";
const DELETE: &str = "*** Delete File:";
const MOVE: &str = "*** Move to:";
const OLD_FILE: &str = "--- ";
const NEW_FILE: &str = "+++ ";
const RENAME_FROM: &str = "rename from ";
const RENAME_TO: &str = "rename to ";
const COPY_TO: &str = "copy to ";

/// Every path a patch would affect, in order: the `*** Begin Patch` format of OpenCode and Codex,
/// and unified or git diffs. `None` when the text has no recognizable header.
pub fn patch_targets(patch: Option<&str>) -> Option<Vec<PatchTarget>> {
    let Some(text) = patch.filter(|text| !text.trim().is_empty()) else { return Some(Vec::new()) };
    let lines: Vec<&str> = split_lines(text);
    let mut parser = PatchParser::default();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if line.starts_with(OLD_FILE) && lines.get(index + 1).is_some_and(|next| next.starts_with(NEW_FILE)) {
            parser.diff(line, lines[index + 1]);
            index += 2;
        } else {
            if !line.starts_with(OLD_FILE) {
                parser.header(line);
            }
            index += 1;
        }
    }
    parser.recognized.then_some(parser.targets)
}

/// Splits at every line break (`\R` of Java: `\r\n`, `\n`, `\r`), keeping trailing empty lines.
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\r' => {
                lines.push(&text[start..at]);
                at += if bytes.get(at + 1) == Some(&b'\n') { 2 } else { 1 };
                start = at;
            }
            b'\n' => {
                lines.push(&text[start..at]);
                at += 1;
                start = at;
            }
            _ => at += 1,
        }
    }
    lines.push(&text[start..]);
    lines
}

#[derive(Default)]
struct PatchParser {
    targets: Vec<PatchTarget>,
    recognized: bool,
    updated: Option<String>,
}

impl PatchParser {
    fn header(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix(ADD) {
            self.add(PatchKind::Write, rest.trim());
        } else if let Some(rest) = line.strip_prefix(UPDATE) {
            self.updated = Some(rest.trim().to_owned());
            self.add(PatchKind::Write, rest.trim());
        } else if let Some(rest) = line.strip_prefix(DELETE) {
            self.add(PatchKind::Delete, rest.trim());
        } else if let Some(rest) = line.strip_prefix(MOVE) {
            if let Some(updated) = self.updated.clone() {
                self.add(PatchKind::MoveFrom, &updated);
            }
            self.add(PatchKind::MoveTo, rest.trim());
        } else {
            self.git_header(line);
        }
    }

    fn git_header(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix(RENAME_FROM) {
            self.add(PatchKind::MoveFrom, unquote(rest));
        } else if let Some(rest) = line.strip_prefix(RENAME_TO) {
            self.add(PatchKind::MoveTo, unquote(rest));
        } else if let Some(rest) = line.strip_prefix(COPY_TO) {
            self.add(PatchKind::Write, unquote(rest));
        }
    }

    fn diff(&mut self, old: &str, new: &str) {
        self.recognized = true;
        let before = diff_path(&old[OLD_FILE.len()..]);
        let after = diff_path(&new[NEW_FILE.len()..]);
        match (before, after) {
            (None, Some(after)) => self.add(PatchKind::Write, after),
            (Some(before), None) => self.add(PatchKind::Delete, before),
            (Some(before), Some(after)) if before == after => self.add(PatchKind::Write, after),
            (Some(before), Some(after)) => {
                self.add(PatchKind::MoveFrom, before);
                self.add(PatchKind::MoveTo, after);
            }
            (None, None) => {}
        }
    }

    fn add(&mut self, kind: PatchKind, path: &str) {
        self.recognized = true;
        if !path.is_empty() {
            self.targets.push(PatchTarget { path: path.to_owned(), kind });
        }
    }
}

/// The diff header path without timestamp or `a/`/`b/` prefix; `None` for `/dev/null`.
fn diff_path(header: &str) -> Option<&str> {
    let path = unquote(header.split('\t').next().unwrap_or(header));
    if path == "/dev/null" {
        return None;
    }
    Some(path.strip_prefix("a/").or_else(|| path.strip_prefix("b/")).unwrap_or(path))
}

fn unquote(text: &str) -> &str {
    let value = text.trim();
    if value.len() > 1 && value.starts_with('"') && value.ends_with('"') {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(patch: &str) -> Vec<(String, PatchKind)> {
        patch_targets(Some(patch)).expect("recognized").into_iter().map(|target| (target.path, target.kind)).collect()
    }

    #[test]
    fn reads_the_begin_patch_format() {
        let found = paths("*** Begin Patch\n*** Add File: a.txt\n*** Update File: b.txt\n*** Move to: c.txt\n*** Delete File: d.txt\n*** End Patch");
        assert_eq!(found, vec![
            ("a.txt".to_owned(), PatchKind::Write),
            ("b.txt".to_owned(), PatchKind::Write),
            ("b.txt".to_owned(), PatchKind::MoveFrom),
            ("c.txt".to_owned(), PatchKind::MoveTo),
            ("d.txt".to_owned(), PatchKind::Delete),
        ]);
    }

    #[test]
    fn reads_unified_and_git_diffs() {
        assert_eq!(paths("--- a/x.py\t2020\n+++ b/x.py\n@@"), vec![("x.py".to_owned(), PatchKind::Write)]);
        assert_eq!(paths("--- /dev/null\r\n+++ b/new.py"), vec![("new.py".to_owned(), PatchKind::Write)]);
        assert_eq!(paths("--- a/old.py\n+++ /dev/null"), vec![("old.py".to_owned(), PatchKind::Delete)]);
        assert_eq!(paths("--- a/o.py\n+++ b/n.py"), vec![("o.py".to_owned(), PatchKind::MoveFrom), ("n.py".to_owned(), PatchKind::MoveTo)]);
        assert_eq!(paths("rename from \"a b\"\nrename to c\ncopy to d"), vec![
            ("a b".to_owned(), PatchKind::MoveFrom),
            ("c".to_owned(), PatchKind::MoveTo),
            ("d".to_owned(), PatchKind::Write),
        ]);
    }

    #[test]
    fn text_without_a_header_is_uninspectable_and_blank_text_names_nothing() {
        assert_eq!(patch_targets(Some("just text\n--- only old")), None);
        assert_eq!(patch_targets(Some("  ")), Some(Vec::new()));
        assert_eq!(patch_targets(None), Some(Vec::new()));
    }

    #[test]
    fn lists_agents_and_prompt_hooks() {
        assert!(agent_ids_text().starts_with("opencode, claude-code, codex"));
        assert_eq!(without_prompt_hook(&["amp".to_owned(), "codex".to_owned(), "nope".to_owned()]), vec!["amp".to_owned()]);
        assert!(FileAction::Create.writes() && !FileAction::Conflict.writes());
        assert_eq!(IntegrationHealth::of(false).status, HealthStatus::Missing);
        assert!(NativeHookInput { event_name: Some("Stop".to_owned()), ..NativeHookInput::default() }.event_in(&["Stop"]));
        assert!(!NativeHookInput::unreadable().event_in(&["Stop"]));
    }
}
