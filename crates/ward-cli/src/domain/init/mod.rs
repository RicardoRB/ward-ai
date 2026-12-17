//! The vocabulary of `ward init`: the Ward-owned sections it writes into files users also edit.

use crate::domain::agent::PlannedFileChange;
use crate::domain::project::Project;

pub mod compatibility;
pub mod descriptions;
pub mod hooks;
pub mod terminal;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A block of `file` between two marker lines that Ward owns; `whole_file` sections may only be
/// written to an absent or empty file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedSection {
    pub file: PathBuf,
    pub begin: String,
    pub end: String,
    pub body: String,
    pub whole_file: bool,
}

impl OwnedSection {
    pub fn text(&self) -> String {
        format!("{}\n{}{}\n", self.begin, self.body, self.end)
    }

    /// The conflict message when [`update`] refuses the file.
    pub fn conflict(&self) -> String {
        let reason = if self.whole_file { " exists and is user-owned" } else { " has malformed or duplicate Ward section markers" };
        format!("{}{reason}", self.file.display())
    }
}

/// What applying a section did, enough to roll it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedSectionChange {
    pub file: PathBuf,
    pub existed: bool,
    pub previous: String,
    pub changed: bool,
}

/// Writes owned sections: the port of the init and prompt-hook use cases.
pub trait OwnedSectionGeneration {
    fn plan(&self, section: &OwnedSection) -> Result<PlannedFileChange, String>;
    fn apply(&self, section: &OwnedSection) -> Result<OwnedSectionChange, String>;
    fn rollback(&self, change: &OwnedSectionChange) -> Result<(), String>;
}

/// Reads a text file Ward may edit; `None` when it is absent.
pub trait ConfigurationStorage {
    fn read(&self, file: &Path) -> Option<String>;
}

/// `original` with the section replaced, or appended when it has no markers; `None` when the
/// markers are malformed or duplicated, or a whole-file section meets user content.
pub fn update(section: &OwnedSection, original: &str) -> Option<String> {
    let (start, end) = (original.find(&section.begin), original.find(&section.end));
    let (Some(start), Some(end)) = (start, end) else {
        return if start.is_none() && end.is_none() { append(section, original) } else { None };
    };
    let duplicated = |marker: &str, at: usize| original[at + 1..].contains(marker);
    if end < start || duplicated(&section.begin, start) || duplicated(&section.end, end) {
        return None;
    }
    let after_end = end + section.end.len();
    let after = if original[after_end..].starts_with('\n') { after_end + 1 } else { after_end };
    Some(format!("{}{}{}", &original[..start], section.text(), &original[after..]))
}

fn append(section: &OwnedSection, original: &str) -> Option<String> {
    if original.is_empty() {
        return Some(section.text());
    }
    if section.whole_file {
        return None;
    }
    Some(format!("{original}{}{}", if original.ends_with('\n') { "\n" } else { "\n\n" }, section.text()))
}

/// The quality presets `ward init` offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Standard,
    Strict,
    Agent,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Standard, Preset::Strict, Preset::Agent];

    pub fn id(self) -> &'static str {
        match self {
            Preset::Standard => "standard",
            Preset::Strict => "strict",
            Preset::Agent => "agent",
        }
    }

    pub fn parse(id: &str) -> Result<Preset, String> {
        Preset::ALL.into_iter().find(|preset| preset.id() == id).ok_or_else(|| {
            let ids: Vec<&str> = Preset::ALL.iter().map(|preset| preset.id()).collect();
            format!("Unknown preset '{id}'. Supported presets: {}", ids.join(", "))
        })
    }

    /// Whether the preset selects the strict gates and thresholds; `None` is no preset.
    pub fn strict_gates(preset: Option<Preset>) -> bool {
        matches!(preset, Some(Preset::Strict | Preset::Agent))
    }

    /// Whether the `ward` gate also checks cycles and feature independence.
    pub fn architecture_cycles(preset: Option<Preset>) -> bool {
        preset == Some(Preset::Strict)
    }
}

/// The `# managed-by` first line of a file init owns.
pub fn marker(preset: Option<Preset>) -> String {
    preset.map_or_else(|| "# managed-by: ward\n".to_owned(), |preset| format!("# managed-by: ward preset={}\n", preset.id()))
}

/// A workspace member: its package name, the member as a project, and the scripts it has now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceMember {
    pub name: String,
    pub project: Project,
    pub scripts: BTreeMap<String, String>,
}

/// The scripts init writes in a member, by the task that runs each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberScripts {
    pub name: String,
    pub directory: PathBuf,
    pub scripts: Vec<(String, String)>,
}

/// What init reads from a `package.json`: the declared packages, dev dependencies last, and the
/// scripts that decide a gate's command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageManifest {
    pub dependencies: BTreeMap<String, String>,
    pub check: Option<String>,
    pub prepare: Option<String>,
    /// The `packageManager` field, such as `yarn@4.5.0`.
    pub package_manager: Option<String>,
}

impl PackageManifest {
    pub fn declares(&self, name: &str) -> bool {
        self.dependencies.contains_key(name)
    }
}

/// One quality gate init can configure: its command and the settings ward.toml gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateOption {
    pub id: String,
    pub command: Vec<String>,
    pub available: bool,
    pub availability: String,
    pub settings: Vec<(String, String)>,
}

impl GateOption {
    /// A gate that runs inside Ward, so it is always available.
    pub fn native(id: &str, availability: &str) -> GateOption {
        GateOption { id: id.to_owned(), command: Vec::new(), available: true, availability: availability.to_owned(), settings: Vec::new() }
    }
}

/// What init writes for the coding agents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentFiles {
    /// Whether init writes the gates' rules into a Ward-owned section of `AGENTS.md`.
    pub rules: bool,
    /// Whether the integrations install the prompt hook.
    pub prompt_hook: bool,
}

/// The answers of one init run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitSelection {
    pub preset: Option<Preset>,
    pub gates: Vec<String>,
    pub integrations: Vec<String>,
    pub architecture: String,
    /// Whether init installs the quality hooks where Git runs them.
    pub quality_hooks: bool,
    /// The CI provider whose workflow init writes, if any.
    pub ci: Option<String>,
    /// Whether the user chose the style, so init writes `ward-architecture.toml` once.
    pub architecture_chosen: bool,
    /// What init writes for the coding agents.
    pub agent_files: AgentFiles,
    /// Whether a workspace member's script that runs another command is replaced.
    pub replace_scripts: bool,
}

/// The architecture styles of the `ward` gate's layer boundaries.
pub const ARCHITECTURES: [&str; 3] = ["layered", "hexagonal", "clean"];

/// The layer boundary of `style`, widened with the FastAPI folder names for a FastAPI project.
pub fn layers(style: &str, fastapi: bool) -> (Vec<String>, Vec<String>) {
    let (from, forbidden): (&[&str], &[&str]) = match style {
        "hexagonal" => (&["domain", "application"], &["adapter", "infrastructure"]),
        "clean" => (&["domain", "core"], &["controller", "adapter", "infrastructure"]),
        _ => (&["controller"], &["repository"]),
    };
    let names = |base: &[&str], extra: &[&str]| -> Vec<String> { base.iter().chain(extra.iter().filter(|_| fastapi)).map(|name| (*name).to_owned()).collect() };
    (names(from, &["routers", "api", "endpoints"]), names(forbidden, &["repositories", "crud"]))
}

/// The `ward` gate's architecture tables.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WardArchitecture {
    pub from: Vec<String>,
    pub forbidden: Vec<String>,
    pub cycle_roots: Vec<String>,
    pub independence: Vec<String>,
}

/// What a toolchain's build-file edit changed, enough to roll it back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildFileChange {
    /// The result line above the tools, such as `Updated pom.xml with Maven tools:`.
    pub heading: String,
    /// The tools added, as the result lists them.
    pub tools: Vec<String>,
    pub warnings: Vec<String>,
    pub restore: Vec<(PathBuf, Option<String>)>,
}

/// A selected gate init leaves out, such as one the project's JDK cannot run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateOmission {
    pub gate: String,
    pub reason: String,
}

impl GateOmission {
    pub fn note(&self) -> String {
        format!("{} omitted: {}", self.gate, self.reason)
    }
}

/// A file a toolchain owns next to ward.toml, such as mypy.ini, and what init does with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigTarget {
    Write { file: PathBuf, content: String },
    Keep { file: PathBuf, detail: Option<String> },
    /// A file or folder an earlier init wrote and init now removes.
    Remove { file: PathBuf, detail: String },
}

impl ConfigTarget {
    pub fn file(&self) -> &Path {
        match self {
            ConfigTarget::Write { file, .. } | ConfigTarget::Keep { file, .. } | ConfigTarget::Remove { file, .. } => file,
        }
    }
}

/// The Xcode scheme the gates of an Xcode project run, its workspace, and the platform it tests on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XcodeTarget {
    pub workspace: Option<String>,
    pub scheme: String,
    pub platform: String,
}

/// Whether the user accepts a version update of a tool the build already declares.
/// Files with the content to put back, `None` for a file to remove.
pub type Restore = Vec<(PathBuf, Option<String>)>;

pub type Approval<'a> = &'a mut dyn FnMut(&compatibility::Finding) -> bool;

/// The files and commands a toolchain changes when init configures it.
pub trait ToolchainSetup {
    /// Whether init sets this project up; a JavaScript package without sources, such as a monorepo
    /// root, is no project.
    fn handles(&self, _project: &Project) -> bool {
        true
    }
    /// Whether the gates' executable runner (`uv`, `mvn` or a wrapper, ...) can run.
    fn runner_available(&self, project: &Project) -> bool;
    /// Whether a gate's own tool, such as `cargo-llvm-cov`, is on the path.
    fn tool_available(&self, _executable: &str) -> bool {
        false
    }
    /// The scheme an Xcode project's gates run, and where; none for another build tool.
    fn xcode(&self, _project: &Project) -> Result<Option<XcodeTarget>, String> {
        Ok(None)
    }
    /// The build files the gates change: the project's own first, then its modules'. `approve`
    /// answers whether a declared tool may move to the version the toolchain needs.
    fn plan_build(&self, project: &Project, gates: &[GateOption], preset: Option<Preset>, approve: Approval) -> Result<Vec<PlannedFileChange>, String>;
    fn apply_build(&self, project: &Project, gates: &[GateOption], preset: Option<Preset>, approve: Approval) -> Result<BuildFileChange, String>;
    /// The user's own config file of `tool` (`mypy`, `coverage`, `pytest`), if any.
    fn user_config(&self, _root: &Path, _tool: &str) -> Option<PathBuf> {
        None
    }
    /// The packages and scripts of the project's `package.json`; empty outside Node.
    fn package_manifest(&self, _root: &Path) -> PackageManifest {
        PackageManifest::default()
    }
    /// Notes about gates the preset leaves out or cannot enforce on this project.
    fn notes(&self, _project: &Project, _preset: Option<Preset>) -> Vec<String> {
        Vec::new()
    }
    /// The JDK that runs the project's build, when the toolchain has one.
    fn runtime_jdk(&self, _project: &Project) -> Option<u32> {
        None
    }
    /// The members of a workspace root that hold sources; none for any other project.
    fn workspace_members(&self, _project: &Project) -> Vec<WorkspaceMember> {
        Vec::new()
    }
    /// The tasks the workspace root's `turbo.json` already defines.
    fn defined_tasks(&self, _root: &Project) -> Vec<String> {
        Vec::new()
    }
    /// Writes the members' scripts and the root's tasks; returns the files to restore and the
    /// scripts kept because they run another command and `replace` is off.
    fn apply_workspace(&self, _root: &Project, _members: &[MemberScripts], _tasks: &[String], _replace: bool) -> Result<(Restore, Vec<String>), String> {
        Ok((Vec::new(), Vec::new()))
    }
    /// The tool config files init writes or keeps for the gates.
    fn config_targets(&self, _project: &Project, _preset: Option<Preset>, _gates: &[GateOption]) -> Vec<ConfigTarget> {
        Vec::new()
    }
    /// The cycle roots and the feature folders of the `ward` gate's strict tables.
    fn architecture(&self, project: &Project, style: &str) -> Result<(Vec<String>, Vec<String>), String>;
    /// The gates of `gates` the project's toolchain cannot run, with the reason.
    fn omissions(&self, _project: &Project, _gates: &[String]) -> Vec<GateOmission> {
        Vec::new()
    }
    /// The modules the per-module gates leave out, relative to the root.
    fn skipped_modules(&self, _project: &Project) -> Vec<String> {
        Vec::new()
    }
}

/// What init reads from the repository besides the build: Git facts that decide which gates are
/// offered.
pub trait InitEnvironment {
    /// The first of `src/main/resources/openapi.{yml,yaml,json}` and `openapi.{yml,yaml,json}` that
    /// Git tracks.
    fn openapi_spec(&self, root: &Path) -> Option<String>;
    /// The FastAPI application the project defines, as `module:attribute`.
    fn fastapi_app(&self, root: &Path) -> Option<String>;
    /// Whether a release tag such as `v1.2.3` is reachable from `HEAD`.
    fn has_release_tag(&self, root: &Path) -> bool;
}

/// Reads, writes and deletes the files init owns.
pub trait InitFiles: ConfigurationStorage {
    fn write(&self, file: &Path, content: &str) -> Result<(), String>;
    /// Restores `file` to `original`, deleting it when it did not exist.
    fn restore(&self, file: &Path, original: Option<&str>) -> Result<(), String>;
    /// Deletes a folder Ward owns and everything in it.
    fn remove_tree(&self, directory: &Path) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(whole_file: bool) -> OwnedSection {
        OwnedSection { file: PathBuf::from("f"), begin: "# b".to_owned(), end: "# e".to_owned(), body: "x\n".to_owned(), whole_file }
    }

    #[test]
    fn appends_replaces_and_refuses() {
        assert_eq!(update(&section(false), "").as_deref(), Some("# b\nx\n# e\n"));
        assert_eq!(update(&section(false), "a").as_deref(), Some("a\n\n# b\nx\n# e\n"));
        assert_eq!(update(&section(false), "a\n").as_deref(), Some("a\n\n# b\nx\n# e\n"));
        assert_eq!(update(&section(false), "a\n# b\nold\n# e\nz\n").as_deref(), Some("a\n# b\nx\n# e\nz\n"));
        assert_eq!(update(&section(false), "# e\n# b\n"), None);
        assert_eq!(update(&section(false), "# b\n# e\n# b\n"), None);
        assert_eq!(update(&section(false), "# b\n"), None);
        assert_eq!(update(&section(true), "user"), None);
        assert_eq!(section(true).conflict(), "f exists and is user-owned");
    }
}
