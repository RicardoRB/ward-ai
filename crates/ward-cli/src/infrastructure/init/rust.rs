//! Init for a Cargo project: it changes no build file, and its cycle roots are the `src` folders of
//! the root crate and the workspace members.

use super::on_path;
use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::init::{Approval, BuildFileChange, GateOption, Preset, ToolchainSetup};
use crate::domain::project::Project;
use crate::infrastructure::project::cargo_members;

pub struct RustSetup;

impl ToolchainSetup for RustSetup {
    /// 0.12.4 looked for `Cargo`, the display name, and so never found cargo; this looks for cargo.
    fn runner_available(&self, _project: &Project) -> bool {
        on_path("cargo")
    }

    fn tool_available(&self, executable: &str) -> bool {
        on_path(executable)
    }

    fn plan_build(&self, project: &Project, _gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<Vec<PlannedFileChange>, String> {
        Ok(vec![PlannedFileChange { file: project.root.join("Cargo.toml"), action: FileAction::Unchanged, details: Vec::new() }])
    }

    fn apply_build(&self, _project: &Project, _gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<BuildFileChange, String> {
        Ok(BuildFileChange::default())
    }

    fn architecture(&self, project: &Project, _style: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let root = &project.root;
        let roots = std::iter::once(root.clone())
            .chain(cargo_members(root))
            .map(|crate_root| crate_root.join("src"))
            .filter(|source| source.is_dir())
            .map(|source| source.strip_prefix(root).unwrap_or(&source).to_string_lossy().replace('\\', "/"))
            .collect();
        Ok((roots, Vec::new()))
    }
}
