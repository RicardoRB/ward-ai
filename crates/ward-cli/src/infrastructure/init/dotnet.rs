//! Init for a .NET project: the stryker-net gate pins Stryker.NET in a local tool manifest when the
//! project has none.

use super::on_path;
use crate::domain::agent::{FileAction, PlannedFileChange};
use crate::domain::init::{Approval, BuildFileChange, GateOption, Preset, ToolchainSetup};
use crate::domain::project::Project;
use std::fs;
use std::path::PathBuf;

const MANIFEST: &str = ".config/dotnet-tools.json";
const STRYKER: &str = "dotnet-stryker";
const CONTENT: &str = "{\n  \"version\": 1,\n  \"isRoot\": true,\n  \"tools\": {\n    \"dotnet-stryker\": {\n      \"version\": \"4.16.0\",\n      \"commands\": [\"dotnet-stryker\"]\n    }\n  }\n}\n";

pub struct DotnetSetup;

/// The manifest to create, when the stryker-net gate needs one and the project has none.
fn needed_manifest(project: &Project, gates: &[GateOption]) -> Option<PathBuf> {
    let manifest = project.root.join(MANIFEST);
    (gates.iter().any(|gate| gate.id == "stryker-net") && !manifest.exists()).then_some(manifest)
}

impl ToolchainSetup for DotnetSetup {
    fn runner_available(&self, project: &Project) -> bool {
        on_path(project.build_executable())
    }

    fn plan_build(&self, project: &Project, gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<Vec<PlannedFileChange>, String> {
        Ok(vec![match needed_manifest(project, gates) {
            Some(file) => PlannedFileChange { file, action: FileAction::Create, details: vec![format!("pin {STRYKER} for the stryker-net gate")] },
            None => PlannedFileChange { file: project.root.join(MANIFEST), action: FileAction::Unchanged, details: Vec::new() },
        }])
    }

    fn apply_build(&self, project: &Project, gates: &[GateOption], _preset: Option<Preset>, _approve: Approval) -> Result<BuildFileChange, String> {
        let Some(manifest) = needed_manifest(project, gates) else { return Ok(BuildFileChange::default()) };
        let written = manifest.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&manifest, CONTENT));
        written.map_err(|error| format!("Cannot write {MANIFEST}: {error}"))?;
        log::info!("event=dotnet-tool-manifest-written");
        Ok(BuildFileChange { heading: format!("Updated {MANIFEST} with .NET tools:"), tools: vec![STRYKER.to_owned()], warnings: Vec::new(), restore: vec![(manifest, None)] })
    }

    fn architecture(&self, _project: &Project, _style: &str) -> Result<(Vec<String>, Vec<String>), String> {
        Ok((Vec::new(), Vec::new()))
    }
}
