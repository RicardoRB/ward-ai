//! `ward init` for one project: the gates a selection resolves to, the plan of the files it changes,
//! and the run that writes them, restoring every file when a step fails.

use super::python::{preset_gates, PythonTools};
use super::templates::{configuration, editorconfig, ward_rules, EDITORCONFIG, WARD_FORMAT};
use crate::application::agent::AgentIntegration;
use crate::domain::agent::{agent_ids, FileAction, IntegrationRequest, IntegrationResult, IntegrationStatus, PlannedFileChange};
use crate::domain::gate_definitions;
use crate::domain::init::{layers, BuildFileChange, ConfigTarget, GateOption, InitFiles, InitSelection, OwnedSection, OwnedSectionChange, OwnedSectionGeneration, Preset, ToolchainSetup, WardArchitecture, ARCHITECTURES};
use crate::domain::project::{Framework, Project};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const NO_INTEGRATION: &str = "none";
const CONFIGURATION: &str = "ward.toml";
const GITIGNORE_BEGIN: &str = "# ward-owned: gitignore v1 begin";
const GITIGNORE_END: &str = "# ward-owned: gitignore v1 end";
const EDITORCONFIG_BEGIN: &str = "# ward-owned: editorconfig v1 begin";
const EDITORCONFIG_END: &str = "# ward-owned: editorconfig v1 end";
const OWNED_MARKERS: [&str; 3] = ["# managed-by: ward", "// managed-by: ward", "<!-- managed-by: ward preset="];
const NO_SPEC_NOTE: &str = " Git tracks no OpenAPI spec, so openapi-lint and openapi-diff are not offered. Commit openapi.yml or openapi.json under src/main/resources or the project root, then run init again to add them.";
const RUNS_INSIDE: &str = "Runs inside Ward; nothing to install.";

/// What a successful run changed, as the result lines show it.
#[derive(Debug, Default)]
pub struct InitResult {
    pub file: PathBuf,
    pub overwritten: bool,
    pub tools: Vec<String>,
    pub preserved: Vec<PathBuf>,
    pub warnings: Vec<String>,
    pub sections: Vec<PathBuf>,
    pub integrations: Vec<IntegrationResult>,
}

pub struct InitService {
    python: Box<dyn ToolchainSetup>,
    files: Box<dyn InitFiles>,
    sections: Box<dyn OwnedSectionGeneration>,
    integrations: Rc<Vec<Box<dyn AgentIntegration>>>,
}

/// The changes a run made so far, undone in reverse order when a later step fails.
#[derive(Default)]
struct Applied {
    integrations: Vec<(String, IntegrationStatus)>,
    build: Option<BuildFileChange>,
    rule_files: Vec<(PathBuf, Option<String>)>,
    sections: Vec<OwnedSectionChange>,
}

impl InitService {
    pub fn new(python: Box<dyn ToolchainSetup>, files: Box<dyn InitFiles>, sections: Box<dyn OwnedSectionGeneration>, integrations: Rc<Vec<Box<dyn AgentIntegration>>>) -> InitService {
        InitService { python, files, sections, integrations }
    }

    pub fn configuration_exists(&self, project: &Project) -> bool {
        self.files.read(&project.root.join(CONFIGURATION)).is_some()
    }

    /// The gates init offers the project; `preset` sets the thresholds.
    fn catalog(&self, project: &Project, preset: Option<Preset>) -> Vec<GateOption> {
        let tools = PythonTools {
            project,
            preset,
            available: self.python.runner_available(project),
            user_mypy: self.python.user_config(&project.root, "mypy").is_some(),
            user_coverage: self.python.user_config(&project.root, "coverage").is_some(),
            pytest_settings: None,
        };
        let mut gates = tools.gates();
        gates.push(GateOption::native("secrets", RUNS_INSIDE));
        gates.push(GateOption::native("vulnerabilities", "Downloads advisory data from osv.dev, and sends no project data."));
        gates.push(GateOption::native("license", "Reads installed dependency metadata, so install dependencies before it runs; a license it cannot find is a finding."));
        gates.push(GateOption::native("dependency-trust", "Sends package names to the public registry; list private names in `internal`."));
        gates
    }

    /// The gate `id` as the project offers it, or why it cannot be selected.
    pub fn gate(&self, project: &Project, id: &str) -> Result<GateOption, String> {
        self.catalog(project, None).into_iter().find(|gate| gate.id == id).ok_or_else(|| format!("Unknown quality gate '{id}'. Supported gates: [{}]", gate_definitions::ids().join(", ")))
    }

    /// The gate ids a preset selects, with the explicit ones after them.
    pub fn preset_gates(preset: Preset, framework: Framework, explicit: &[String]) -> Vec<String> {
        let mut gates: Vec<String> = preset_gates(preset, framework).iter().map(|gate| (*gate).to_owned()).collect();
        if preset == Preset::Agent {
            gates.extend(["vulnerabilities", "license", "dependency-trust"].map(str::to_owned));
        }
        for gate in explicit {
            if !gates.contains(gate) {
                gates.push(gate.clone());
            }
        }
        gates
    }

    /// The configured gates in ward.toml order: the selection, then ward-format.
    pub fn selected_gates(&self, project: &Project, selection: &InitSelection) -> Result<Vec<GateOption>, String> {
        let catalog = self.catalog(project, selection.preset);
        let mut gates = Vec::new();
        for id in &selection.gates {
            let offered = self.gate(project, id)?;
            gates.push(catalog.iter().find(|gate| gate.id == *id).cloned().unwrap_or(offered));
        }
        gates.push(GateOption::native(WARD_FORMAT, ""));
        Ok(gates)
    }

    /// Whether Git tracks an OpenAPI spec, for which a preset adds the OpenAPI gates.
    pub fn tracked_openapi_spec(&self, project: &Project) -> bool {
        self.python.tracked_openapi_spec(&project.root)
    }

    /// The notes of the plan's ward.toml line and of the result's warnings.
    fn notes(&self, project: &Project) -> Vec<String> {
        let http = matches!(project.framework, Framework::Django | Framework::FastApi | Framework::Flask);
        if http && !self.tracked_openapi_spec(project) {
            vec![format!("The {} project serves HTTP.{NO_SPEC_NOTE}", project.framework.display_name())]
        } else {
            Vec::new()
        }
    }

    pub fn validate_architecture(id: &str) -> Result<(), String> {
        if ARCHITECTURES.contains(&id) { Ok(()) } else { Err(format!("Unknown architecture '{id}'. Supported architectures: layered, hexagonal, clean")) }
    }

    fn validate_integrations(ids: &[String]) -> Result<(), String> {
        if ids.is_empty() {
            return Err("Select at least one integration, or choose none.".to_owned());
        }
        if ids.iter().any(|id| id == NO_INTEGRATION) && ids.len() > 1 {
            return Err("The no-integration choice cannot be combined with another integration.".to_owned());
        }
        match ids.iter().find(|id| *id != NO_INTEGRATION && !agent_ids().contains(&id.as_str())) {
            Some(id) => Err(format!("Unknown integration '{id}'. Supported integrations: none, {}", agent_ids().join(", "))),
            None => Ok(()),
        }
    }

    fn architecture(&self, project: &Project, selection: &InitSelection) -> Result<WardArchitecture, String> {
        let (from, forbidden) = layers(&selection.architecture, project.framework == Framework::FastApi);
        let (cycle_roots, independence) = if Preset::architecture_cycles(selection.preset) { self.python.architecture(project, &selection.architecture)? } else { (Vec::new(), Vec::new()) };
        Ok(WardArchitecture { from, forbidden, cycle_roots, independence })
    }

    fn adapters(&self, selection: &InitSelection) -> Vec<&dyn AgentIntegration> {
        selection.integrations.iter().filter_map(|id| self.integrations.iter().find(|adapter| adapter.id() == id).map(AsRef::as_ref)).collect()
    }

    fn request(project: &Project, adapter: &dyn AgentIntegration, prompt_hook: bool) -> IntegrationRequest {
        IntegrationRequest { prompt_hook, ..IntegrationRequest::install() }.for_project(&project.install_path(adapter.installs_at_repository_root()))
    }

    /// The files a run would change, in the order 0.12.x lists them.
    pub fn plan(&self, project: &Project, selection: &InitSelection) -> Result<Vec<PlannedFileChange>, String> {
        Self::validate_integrations(&selection.integrations)?;
        let gates = self.selected_gates(project, selection)?;
        let architecture = self.architecture(project, selection)?;
        let file = project.root.join(CONFIGURATION);
        let action = match self.files.read(&file) {
            None => FileAction::Create,
            Some(existing) if configuration(&gates, selection.preset, project, &architecture, false) == existing => FileAction::Unchanged,
            Some(_) => FileAction::Modify,
        };
        let mut changes = vec![PlannedFileChange { file, action, details: self.notes(project) }];
        for adapter in self.adapters(selection) {
            changes.extend(adapter.plan(project.install_root(adapter.installs_at_repository_root()), &Self::request(project, adapter, selection.prompt_hook))?);
        }
        changes.push(self.python.plan_build(project, &gates)?);
        let rule_files = self.rule_files(project, selection.preset, &gates);
        changes.extend(rule_files.iter().map(|(target, action)| PlannedFileChange { file: target.file().to_path_buf(), action: *action, details: detail(target) }));
        for section in self.owned_sections(project, &gates) {
            changes.push(self.sections.plan(&section)?);
        }
        if self.files.read(&project.root.join(EDITORCONFIG)).is_some() {
            changes.push(PlannedFileChange { file: project.root.join(EDITORCONFIG), action: FileAction::PreserveUserOwned, details: vec!["Ward formats with this .editorconfig; init leaves it byte for byte, and keys it leaves unset use Ward's defaults.".to_owned()] });
        }
        Ok(changes)
    }

    /// The tool config files and `ward-rules.toml`, each with what init does to it.
    fn rule_files(&self, project: &Project, preset: Option<Preset>, gates: &[GateOption]) -> Vec<(ConfigTarget, FileAction)> {
        let mut targets = self.python.config_targets(project, preset, gates);
        targets.push(ConfigTarget::Write { file: project.root.join("ward-rules.toml"), content: ward_rules(preset, project) });
        targets
            .into_iter()
            .map(|target| {
                let action = match &target {
                    ConfigTarget::Keep { .. } => FileAction::PreserveUserOwned,
                    ConfigTarget::Write { file, content } => match self.files.read(file) {
                        None => FileAction::Create,
                        Some(existing) if !OWNED_MARKERS.iter().any(|marker| existing.starts_with(marker)) => FileAction::PreserveUserOwned,
                        Some(existing) if existing == *content => FileAction::Unchanged,
                        Some(_) => FileAction::Modify,
                    },
                };
                (target, action)
            })
            .collect()
    }

    fn owned_sections(&self, project: &Project, gates: &[GateOption]) -> Vec<OwnedSection> {
        let mut sections = vec![OwnedSection { file: project.root.join(".gitignore"), begin: GITIGNORE_BEGIN.to_owned(), end: GITIGNORE_END.to_owned(), body: ".ward/reports/\nmutants/\n.coverage\n.ward/cache/\n".to_owned(), whole_file: false }];
        if gates.iter().any(|gate| gate.id == WARD_FORMAT) && self.files.read(&project.root.join(EDITORCONFIG)).is_none() {
            sections.push(OwnedSection { file: project.root.join(EDITORCONFIG), begin: EDITORCONFIG_BEGIN.to_owned(), end: EDITORCONFIG_END.to_owned(), body: editorconfig(&project.languages), whole_file: true });
        }
        sections
    }

    /// Writes every file of the plan and ward.toml; a failure restores what the run changed.
    pub fn initialize(&self, project: &Project, selection: &InitSelection, overwrite: bool) -> Result<InitResult, String> {
        log::info!("event=initialization-start overwrite={overwrite}");
        Self::validate_integrations(&selection.integrations)?;
        let file = project.root.join(CONFIGURATION);
        let original = self.files.read(&file);
        if original.is_some() && !overwrite {
            log::info!("event=initialization-complete status=ownership-conflict");
            return Err(format!("{} already exists. Nothing was changed.", file.display()));
        }
        let gates = self.selected_gates(project, selection)?;
        let mut applied = Applied::default();
        let outcome = self.apply(project, selection, &gates, &mut applied).and_then(|mut result| {
            let architecture = self.architecture(project, selection)?;
            self.files.write(&file, &configuration(&gates, selection.preset, project, &architecture, selection.prompt_hook))?;
            result.file = file.clone();
            result.overwritten = overwrite;
            Ok(result)
        });
        match outcome {
            Ok(result) => {
                log::info!("event=initialization-complete status=applied");
                Ok(result)
            }
            Err(message) => {
                self.rollback(project, &applied);
                log::warn!("event=initialization-rollback status=applied");
                if let Some(original) = original {
                    let _ = self.files.restore(&file, Some(&original));
                }
                Err(message)
            }
        }
    }

    fn apply(&self, project: &Project, selection: &InitSelection, gates: &[GateOption], applied: &mut Applied) -> Result<InitResult, String> {
        let mut result = InitResult { warnings: self.notes(project), ..InitResult::default() };
        for adapter in self.adapters(selection) {
            let mut installed = adapter.integrate(project.install_root(adapter.installs_at_repository_root()), &Self::request(project, adapter, selection.prompt_hook))?;
            installed.capabilities = adapter.capabilities().to_vec();
            applied.integrations.push((adapter.id().to_owned(), installed.status));
            let conflict = installed.status == IntegrationStatus::Conflict;
            result.integrations.push(installed);
            if conflict {
                return Err(format!("Cannot initialize {}: selected integration conflicts with user-owned content.", project.root.display()));
            }
        }
        let build = self.python.apply_build(project, gates)?;
        result.tools.clone_from(&build.tools);
        applied.build = Some(build);
        for (target, action) in self.rule_files(project, selection.preset, gates) {
            match (target, action) {
                (ConfigTarget::Write { file, content }, FileAction::Create | FileAction::Modify) => {
                    applied.rule_files.push((file.clone(), self.files.read(&file)));
                    self.files.write(&file, &content)?;
                }
                (target, FileAction::PreserveUserOwned) => {
                    result.warnings.extend(detail(&target));
                    result.preserved.push(target.file().to_path_buf());
                }
                _ => {}
            }
        }
        for section in self.owned_sections(project, gates) {
            let change = self.sections.apply(&section)?;
            if change.changed {
                result.sections.push(change.file.clone());
            }
            applied.sections.push(change);
        }
        Ok(result)
    }

    fn rollback(&self, project: &Project, applied: &Applied) {
        for change in applied.sections.iter().rev() {
            let _ = self.sections.rollback(change);
        }
        for (file, original) in applied.rule_files.iter().rev() {
            let _ = self.files.restore(file, original.as_deref());
        }
        for (file, original) in applied.build.iter().flat_map(|build| build.restore.iter()) {
            let _ = self.files.restore(file, original.as_deref());
        }
        for (id, status) in &applied.integrations {
            if *status != IntegrationStatus::Changed {
                continue;
            }
            if let Some(adapter) = self.integrations.iter().find(|adapter| adapter.id() == id) {
                let request = IntegrationRequest::removal().for_project(&project.install_path(adapter.installs_at_repository_root()));
                let _ = adapter.integrate(project.install_root(adapter.installs_at_repository_root()), &request);
            }
        }
    }
}

fn detail(target: &ConfigTarget) -> Vec<String> {
    match target {
        ConfigTarget::Keep { detail: Some(detail), .. } => vec![detail.clone()],
        _ => Vec::new(),
    }
}

/// The relative path a plan line shows.
pub fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root).unwrap_or(file).to_string_lossy().into_owned()
}
