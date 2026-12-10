//! Coding-agent integrations: the adapter contracts, the use case that installs one in the project
//! containing a path, and the scope that decides which projects a hook checks.

use crate::domain::agent::{agent_ids_text, Capability, IntegrationHealth, IntegrationRequest, IntegrationResult, NativeHookInput, NativeHookOutcome, PlannedFileChange, PROMPT_HOOK_IDS};
use crate::domain::config::{WardError, FILE_NAME};
use crate::domain::project::{PathKinds, Project, ProjectDiscovery, ProjectInspection};
use crate::domain::prompt::PromptInput;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Installs, refreshes and removes one agent's Ward-owned files, never a user's.
pub trait AgentIntegration {
    /// The agent id used on the command line, such as `claude-code`.
    fn id(&self) -> &'static str;

    /// What the installed integration enforces.
    fn capabilities(&self) -> &'static [Capability] {
        &[]
    }

    /// Whether a nested project is installed at the repository root, where agent sessions start.
    fn installs_at_repository_root(&self) -> bool {
        false
    }

    /// Whether the agent has a prompt event that can reject a prompt.
    fn supports_prompt_hook(&self) -> bool {
        PROMPT_HOOK_IDS.contains(&self.id())
    }

    /// Applies `request` under `root`.
    ///
    /// # Errors
    /// A message when a file cannot be read or written; written files are rolled back where the
    /// integration keeps a snapshot.
    fn integrate(&self, root: &Path, request: &IntegrationRequest) -> Result<IntegrationResult, String>;

    /// What applying `request` under `root` would change, conflicts included, without writing.
    ///
    /// # Errors
    /// A message when a file cannot be read.
    fn plan(&self, root: &Path, request: &IntegrationRequest) -> Result<Vec<PlannedFileChange>, String>;

    /// Whether the integration of the project at `project_path` below `root` is installed.
    fn installed(&self, _root: &Path, _project_path: &str) -> bool {
        false
    }

    /// Whether the integration is installed, for `ward doctor`.
    fn health(&self, root: &Path, project_path: &str) -> IntegrationHealth {
        IntegrationHealth::of(self.installed(root, project_path))
    }

    /// The native hook protocol of a harness that `ward hook native` serves.
    fn protocol(&self) -> Option<&dyn NativeHookProtocol> {
        None
    }
}

/// How one harness's native hook events and responses look.
pub trait NativeHookProtocol {
    /// The harness-neutral event of `payload`; `None` when it is not valid for the harness.
    fn parse(&self, payload: &str) -> Option<NativeHookInput>;

    /// Whether `input` is the harness's turn-end event.
    fn turn_ends(&self, input: &NativeHookInput) -> bool;

    /// `outcome` in the harness's response format.
    fn serialize(&self, outcome: &NativeHookOutcome) -> String;

    /// The stdout that delivers post-edit findings, for harnesses that read them only there;
    /// `None` sends them to stderr with a failing exit status.
    fn post_edit_feedback(&self, _findings: &str) -> Option<String> {
        None
    }

    /// The prompt a prompt-submit payload carries; `None` for another event.
    fn parse_prompt(&self, _payload: &str) -> Option<PromptInput> {
        None
    }

    /// The stdout that rejects a submitted prompt for `reason`.
    fn block_prompt(&self, _reason: &str) -> String {
        String::new()
    }

    /// True for harnesses that refuse a tool call only on exit status 2.
    fn denies_with_exit_status(&self) -> bool {
        false
    }
}

/// Installs, refreshes and removes agent integrations in the project containing a path.
pub struct IntegrationService {
    detector: Rc<dyn ProjectInspection>,
    integrations: Rc<Vec<Box<dyn AgentIntegration>>>,
}

impl IntegrationService {
    pub fn new(detector: Rc<dyn ProjectInspection>, integrations: Rc<Vec<Box<dyn AgentIntegration>>>) -> IntegrationService {
        IntegrationService { detector, integrations }
    }

    /// Every integration, by id.
    pub fn find(&self, agent: &str) -> Option<&dyn AgentIntegration> {
        self.integrations.iter().find(|candidate| candidate.id() == agent).map(AsRef::as_ref)
    }

    /// Applies `request` to the integration `agent` in the project containing `start`.
    ///
    /// # Errors
    /// An unknown agent, a directory in no project, or a file that cannot be written.
    pub fn integrate(&self, agent: &str, start: &Path, request: &IntegrationRequest) -> Result<IntegrationResult, WardError> {
        log::info!("event=integration-start agent={agent} operation={}", if request.remove { "remove" } else { "install" });
        let adapter = self.find(agent).ok_or_else(|| WardError::new(format!("Unknown agent '{agent}'. Supported agents: {}", agent_ids_text())))?;
        let project = self.detector.detect(start).ok_or_else(|| WardError::new(format!("No supported project detected in {}.", start.display())))?;
        // Agent sessions start at the repository root, so nested projects install there when they can.
        let shared = adapter.installs_at_repository_root();
        let result = adapter.integrate(project.install_root(shared), &request.for_project(&project.install_path(shared))).map_err(WardError::new)?;
        log::info!("event=integration-complete agent={agent} status=completed");
        Ok(result.with_capabilities(adapter.capabilities()))
    }
}

/// The standard input a hook or the agent menu reads from.
pub trait Console {
    /// One line without its line break; `None` at the end of the input.
    fn read_line(&self) -> Option<String>;
    /// At most `limit + 1` bytes of the input, so a caller can tell an oversized payload.
    fn read_payload(&self, limit: usize) -> Vec<u8>;
    /// Whether the input is a terminal, which sends no hook payload.
    fn interactive(&self) -> bool;
}

/// Whether a directory has changes Git reports.
pub trait ProjectChanges {
    fn changed_below(&self, directory: &Path) -> bool;

    /// The files changed or added below `directory`, relative to it.
    fn changed_files(&self, _directory: &Path) -> Vec<PathBuf> {
        Vec::new()
    }
}

/// Decides which projects a hook checks. A nested project shares the agent session with the rest
/// of the repository, so its turn-end check runs only when the turn left a change below it. A hook
/// started outside any project checks each configured project its edits, or at turn end its
/// changes, fall in.
pub struct HookScope {
    detector: Rc<dyn ProjectInspection>,
    discovery: Rc<dyn ProjectDiscovery>,
    changes: Box<dyn ProjectChanges>,
    paths: Box<dyn PathKinds>,
}

impl HookScope {
    pub fn new(detector: Rc<dyn ProjectInspection>, discovery: Rc<dyn ProjectDiscovery>, changes: Box<dyn ProjectChanges>, paths: Box<dyn PathKinds>) -> HookScope {
        HookScope { detector, discovery, changes, paths }
    }

    /// Whether the turn-end check of the project containing `start` should run.
    pub fn applies(&self, start: &Path) -> bool {
        let Some(project) = self.detector.detect(start).filter(Project::nested) else { return true };
        let changed = self.changes.changed_below(&project.root);
        log::info!("event=turn-end-scope nested=true changed={changed}");
        changed
    }

    /// The files the turn changed below `project`: a turn-end check names them, so an edited file
    /// is analysed even when it looks minified.
    pub fn turn_files(&self, project: &Path) -> Vec<PathBuf> {
        self.changes.changed_files(project).into_iter().map(|file| project.join(file)).collect()
    }

    /// The directories whose turn-end check runs: `start` itself inside a project, otherwise every
    /// configured project of the repository with changes.
    pub fn turn_end_projects(&self, start: &Path) -> Vec<PathBuf> {
        if self.detector.detect(start).is_some() {
            return if self.applies(start) { vec![start.to_path_buf()] } else { Vec::new() };
        }
        let changed: Vec<PathBuf> = self
            .discovery
            .discover(start)
            .into_iter()
            .map(|found| found.project)
            .filter(|project| self.configured(project))
            .map(|project| project.root)
            .filter(|root| self.changes.changed_below(root))
            .collect();
        log::info!("event=turn-end-scope routed=true projects={}", changed.len());
        changed
    }

    /// `edited` grouped by the directory whose partial check covers them, in first-seen order:
    /// `start` inside a project, otherwise the configured project of each path. Paths in no
    /// configured project are dropped.
    pub fn edited_projects(&self, start: &Path, edited: &[PathBuf]) -> Vec<(PathBuf, Vec<PathBuf>)> {
        if self.detector.detect(start).is_some() {
            return vec![(start.to_path_buf(), edited.to_vec())];
        }
        let mut projects: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
        for path in edited {
            let Some(root) = self.project_of(path) else { continue };
            match projects.iter_mut().find(|(known, _)| *known == root) {
                Some((_, paths)) => paths.push(path.clone()),
                None => projects.push((root, vec![path.clone()])),
            }
        }
        log::info!("event=edit-scope routed=true projects={}", projects.len());
        projects
    }

    /// A deleted file, or one in a deleted directory, belongs to the nearest directory left.
    fn project_of(&self, path: &Path) -> Option<PathBuf> {
        let directory = path.ancestors().skip(1).find(|dir| self.paths.is_directory(dir))?;
        self.detector.detect(directory).filter(|project| self.configured(project)).map(|project| project.root)
    }

    fn configured(&self, project: &Project) -> bool {
        self.paths.is_file(&project.root.join(FILE_NAME))
    }
}
