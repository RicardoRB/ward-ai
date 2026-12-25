//! `ward init` for one project: the gates a selection resolves to, the plan of the files it changes,
//! and the run that writes them, restoring every file when a step fails.

use super::{agent_rules, ci, crap};
use super::dotnet::{self, DotnetTools};
use super::jvm::{self, JvmTools};
use super::node::{self, NodeTools};
use super::python::{self, PythonTools};
use super::rust::{self, RustTools};
use super::swift::{self, SwiftTools};
use super::turbo::{self, Member};
use super::templates::{architecture_file, configuration, editorconfig, ward_rules, ARCHITECTURE_BEGIN, ARCHITECTURE_END, ARCHITECTURE_FILE, EDITORCONFIG, WARD_FORMAT};
use crate::application::agent::AgentIntegration;
use crate::domain::agent::{agent_ids, FileAction, IntegrationRequest, IntegrationResult, IntegrationStatus, PlannedFileChange};
use crate::domain::config::ConfigurationReader;
use crate::domain::gate_definitions;
use crate::domain::init::hooks::{HookChange, HookPlacement, QualityHooks};
use crate::domain::init::{layers, Approval, BuildFileChange, ConfigTarget, GateOmission, GateOption, InitEnvironment, InitFiles, InitSelection, OwnedSection, OwnedSectionChange, OwnedSectionGeneration, Preset, ToolchainSetup, WardArchitecture, ARCHITECTURES};
use crate::domain::project::{BuildTool, DiscoveredProject, Framework, Language, Project, ProjectDiscovery, TaskRunner, Toolchain};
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
/// The OpenAPI gates, in the order a preset adds them; only a strict preset adds the last.
const OPENAPI_GATES: [&str; 3] = ["openapi-lint", "openapi-diff", "openapi-compat"];
const RUNS_INSIDE: &str = "Runs inside Ward; nothing to install.";
const SHARED_DIRECTORY: &str = "A Python project shares this directory with the Node project, so init did not configure it. One ward.toml serves one project per directory.";
const NO_BRANCH_MINIMUM: &str = "The coverage tool of this project measures no branches (Bun), so the coverage check has a line minimum and no minimum-branches.";
const SKIPPED_MODULES: &str = "These modules are left out of the gates that init places per module, because they have no Java or Kotlin sources: ";

/// What a successful run changed, as the result lines show it.
#[derive(Debug, Default)]
pub struct InitResult {
    pub file: PathBuf,
    pub overwritten: bool,
    /// The line above the tools, such as `Updated pom.xml with Maven tools:`.
    pub tools_heading: String,
    pub tools: Vec<String>,
    pub preserved: Vec<PathBuf>,
    pub warnings: Vec<String>,
    pub sections: Vec<PathBuf>,
    pub integrations: Vec<IntegrationResult>,
}

pub struct InitService {
    setups: Vec<(Toolchain, Box<dyn ToolchainSetup>)>,
    environment: Box<dyn InitEnvironment>,
    files: Box<dyn InitFiles>,
    sections: Box<dyn OwnedSectionGeneration>,
    integrations: Rc<[Box<dyn AgentIntegration>]>,
    /// The Ward release a CI workflow installs.
    version: String,
    hooks: Box<dyn QualityHooks>,
    discovery: Rc<dyn ProjectDiscovery>,
    /// Reads an existing ward.toml, whose checks a reconfiguring wizard starts from.
    configurations: Option<Box<dyn ConfigurationReader>>,
}

/// The changes a run made so far, undone in reverse order when a later step fails.
#[derive(Default)]
struct Applied {
    integrations: Vec<(String, IntegrationStatus)>,
    hooks: Option<HookChange>,
    build: Option<BuildFileChange>,
    rule_files: Vec<(PathBuf, Option<String>)>,
    /// The members' files and the workspace files of a Turborepo root, restored after the root's build.
    members: Vec<(PathBuf, Option<String>)>,
    sections: Vec<OwnedSectionChange>,
}

/// Construction of the service.
impl InitService {
    pub fn new(setups: Vec<(Toolchain, Box<dyn ToolchainSetup>)>, environment: Box<dyn InitEnvironment>, files: Box<dyn InitFiles>, sections: Box<dyn OwnedSectionGeneration>, integrations: Rc<[Box<dyn AgentIntegration>]>, hooks: Box<dyn QualityHooks>, discovery: Rc<dyn ProjectDiscovery>) -> InitService {
        InitService { setups, environment, files, sections, integrations, version: "dev".to_owned(), hooks, discovery, configurations: None }
    }

    /// The service with the Ward release a CI workflow installs.
    pub fn with_version(self, version: &str) -> InitService {
        InitService { version: version.to_owned(), ..self }
    }

    /// The service reading an existing ward.toml to prefill the wizard's gates.
    pub fn with_configurations(self, configurations: Box<dyn ConfigurationReader>) -> InitService {
        InitService { configurations: Some(configurations), ..self }
    }
}

/// The projects of the repository and the toolchains this build configures.
impl InitService {
    /// Every project of the repository containing `start`.
    pub fn discover(&self, start: &Path) -> Vec<DiscoveredProject> {
        self.discovery.discover(start)
    }

    /// The projects init configures beside a Turborepo root: its members of another language.
    pub fn own_language_members(&self, project: &Project) -> Vec<Project> {
        if project.task_runner == TaskRunner::Turbo { self.discovery.own_language_members(&project.root) } else { Vec::new() }
    }

    /// The note for a Node project whose directory also holds a Python project, which one ward.toml
    /// cannot serve.
    fn shared_directory_note(&self, project: &Project) -> Option<String> {
        let python_here = project.build_tool.toolchain() == Toolchain::Node && self.discover(&project.root).iter().any(|other| other.project.build_tool.toolchain() == Toolchain::Python && other.project.root == project.root);
        python_here.then(|| SHARED_DIRECTORY.to_owned())
    }

    /// Whether this build configures the project's toolchain.
    pub fn supports(&self, project: &Project) -> bool {
        self.setups.iter().any(|(toolchain, _)| *toolchain == project.build_tool.toolchain())
    }

    /// Whether the project is one init sets up at all.
    pub fn handles(&self, project: &Project) -> bool {
        self.setup(project).is_ok_and(|setup| setup.handles(project))
    }

    fn setup(&self, project: &Project) -> Result<&dyn ToolchainSetup, String> {
        let toolchain = project.build_tool.toolchain();
        self.setups.iter().find(|(owner, _)| *owner == toolchain).map(|(_, setup)| setup.as_ref()).ok_or_else(|| format!("ward init does not configure {} projects.", project.build_tool.display_name()))
    }

    pub fn configuration_exists(&self, project: &Project) -> bool {
        self.files.read(&project.root.join(CONFIGURATION)).is_some()
    }
}

/// The quality hooks of the Git repository.
impl InitService {
    /// The quality-hook files an install at `placement` would change.
    pub fn plan_quality_hooks(&self, project: &Project, placement: &HookPlacement) -> Vec<PlannedFileChange> {
        self.hooks.plan(project, placement)
    }

    pub fn install_quality_hooks(&self, project: &Project, placement: &HookPlacement) -> Result<HookChange, String> {
        self.hooks.apply(project, placement)
    }

    pub fn rollback_quality_hooks(&self, change: &HookChange) {
        self.hooks.rollback(change);
    }

    /// Removes the project's quality-hook sections, or with `dry_run` lists the files.
    pub fn remove_quality_hooks(&self, project: &Project, dry_run: bool) -> Result<IntegrationResult, String> {
        self.hooks.remove(project, dry_run)
    }

    /// This clone's `core.hooksPath`, when it is set.
    pub fn hooks_path(&self, project: &Project) -> Option<String> {
        self.hooks.hooks_path(project)
    }
}

/// The gates init offers and the ones a preset or a selection chooses.
impl InitService {
    /// The gates init offers the project; `preset` sets the thresholds.
    fn catalog(&self, project: &Project, preset: Option<Preset>) -> Result<Vec<GateOption>, String> {
        let setup = self.setup(project)?;
        let mut gates = match project.build_tool.toolchain() {
            Toolchain::Jvm => JvmTools { project, preset, available: setup.runner_available(project), release_tag: self.environment.has_release_tag(&project.root) }.gates(),
            Toolchain::Rust => RustTools { preset, cargo: setup.runner_available(project), llvm_cov: setup.tool_available("cargo-llvm-cov"), mutants: setup.tool_available("cargo-mutants") }.gates(),
            Toolchain::Dotnet => DotnetTools { preset, available: setup.runner_available(project) }.gates(),
            Toolchain::Swift => SwiftTools { preset, available: setup.runner_available(project), xcode: setup.xcode(project)? }.gates(),
            Toolchain::Node => {
                let tools = self.node_tools(setup, project, preset);
                if project.task_runner == TaskRunner::Turbo { turbo::root_gates(tools.gates(), project.build_tool) } else { tools.gates() }
            }
            _ => PythonTools {
                project,
                preset,
                available: setup.runner_available(project),
                user_mypy: setup.user_config(&project.root, "mypy").is_some(),
                user_coverage: setup.user_config(&project.root, "coverage").is_some(),
                pytest_settings: None,
            }
            .gates(),
        };
        // secrets goes between a toolchain's analysis gates and its build policy gates.
        let policy = gates.iter().position(|gate| ["build-policy", "api-compat", "command"].contains(&gate.id.as_str())).unwrap_or(gates.len());
        gates.insert(policy, GateOption::native("secrets", RUNS_INSIDE));
        if let Some(spec) = self.environment.openapi_spec(&project.root) {
            let setting = |key: &str, value: &str| (key.to_owned(), value.to_owned());
            gates.push(GateOption { settings: vec![setting("spec", &spec)], ..GateOption::native("openapi-lint", "Ward's own rules; no executable is needed.") });
            gates.push(GateOption { settings: vec![setting("spec", &spec)], ..GateOption::native("openapi-diff", RUNS_INSIDE) });
            gates.push(GateOption { settings: vec![setting("spec", &spec), setting("base", "origin/main")], ..GateOption::native("openapi-compat", RUNS_INSIDE) });
        }
        if self.crap_setup(setup, project).is_some() {
            gates.push(crap::option());
        }
        gates.push(GateOption::native("vulnerabilities", "Downloads advisory data from osv.dev, and sends no project data."));
        gates.push(GateOption::native("license", "Reads installed dependency metadata, so install dependencies before it runs; a license it cannot find is a finding."));
        gates.push(GateOption::native("dependency-trust", "Sends package names to the public registry; list private names in `internal`."));
        Ok(gates)
    }

    /// The gates the wizard lists, without those the project's JDK cannot run, and a note for each of those.
    pub fn wizard_gates(&self, project: &Project) -> Result<(Vec<GateOption>, Vec<String>), String> {
        let offered = self.catalog(project, None)?;
        let ids: Vec<String> = offered.iter().map(|gate| gate.id.clone()).collect();
        let omissions = self.setup(project)?.omissions(project, &ids);
        let listed = offered.into_iter().filter(|gate| omissions.iter().all(|omission| omission.gate != gate.id)).collect();
        Ok((listed, omissions.iter().map(GateOmission::note).collect()))
    }

    /// The enabled checks of the existing ward.toml that init offers, in declaration order, so a
    /// reconfiguring wizard starts from them.
    pub fn previous_gates(&self, project: &Project) -> Vec<String> {
        let read = self.configurations.as_ref().map(|reader| reader.read(&project.root.join(CONFIGURATION)));
        let Some(Ok(configuration)) = read else {
            log::info!("event=init-reconfigure-prefill status=unreadable");
            return Vec::new();
        };
        let offered: Vec<String> = self.catalog(project, None).unwrap_or_default().into_iter().map(|gate| gate.id).collect();
        configuration.checks.into_iter().filter(|check| check.enabled && offered.contains(&check.name)).map(|check| check.name).collect()
    }

    /// Where the `crap` gate goes, for a toolchain whose coverage report init configures: not
    /// Android, whose report is elsewhere, nor a Node runner that writes no lcov.
    fn crap_setup(&self, setup: &dyn ToolchainSetup, project: &Project) -> Option<crap::Setup> {
        match project.build_tool.toolchain() {
            Toolchain::Python => Some(crap::Setup { needs: "pytest", also_after: &["coverage"], settings: vec![("report".to_owned(), python::REPORT.to_owned())] }),
            Toolchain::Rust => Some(crap::Setup { needs: "coverage", also_after: &[], settings: vec![("report".to_owned(), rust::REPORT.to_owned())] }),
            Toolchain::Dotnet => Some(crap::Setup { needs: "coverage", also_after: &[], settings: vec![("report".to_owned(), dotnet::REPORT.to_owned())] }),
            Toolchain::Jvm if project.framework != Framework::Android => Some(crap::Setup { needs: "coverage", also_after: &[], settings: Vec::new() }),
            Toolchain::Node if project.task_runner != TaskRunner::Turbo => {
                let test = self.node_tools(setup, project, None).test_gate;
                [node::VITEST, node::JEST, node::BUN_TEST].contains(&test).then_some(crap::Setup { needs: test, also_after: &["coverage"], settings: Vec::new() })
            }
            _ => None,
        }
    }

    /// The gate `id` as the project offers it, or why it cannot be selected.
    pub fn gate(&self, project: &Project, id: &str) -> Result<GateOption, String> {
        if ["ward", WARD_FORMAT].contains(&id) {
            return Err(format!("Quality gate '{id}' comes with a preset: use --preset standard, strict or agent instead of --gate {id}."));
        }
        if id == crap::CRAP && self.crap_setup(self.setup(project)?, project).is_none() {
            return Err(crap::MANUAL_STEP.to_owned());
        }
        if OPENAPI_GATES.contains(&id) && !self.tracked_openapi_spec(project) {
            let export = if project.framework == Framework::FastApi { self.fastapi_export(project) } else { String::new() };
            return Err(format!("{id} checks a committed OpenAPI spec, so it is offered only when Git tracks openapi.yml, openapi.yaml, or openapi.json in src/main/resources or the project root.{export}"));
        }
        if id == "api-compat" && !self.environment.has_release_tag(&project.root) {
            return Err("api-compat compares sources with the latest release tag, so it is offered only when a tag such as v1.2.3 is reachable from HEAD. Fetch tags or create one.".to_owned());
        }
        let gate = self.catalog(project, None)?.into_iter().find(|gate| gate.id == id).ok_or_else(|| format!("Unknown quality gate '{id}'. Supported gates: [{}]", gate_definitions::ids().join(", ")))?;
        match self.setup(project)?.omissions(project, &[id.to_owned()]).first() {
            Some(omission) => Err(format!("Quality gate '{id}' cannot run on this project's JDK: {}.", omission.reason)),
            None => Ok(gate),
        }
    }

    fn toolchain_preset_gates(&self, project: &Project, preset: Preset) -> Vec<String> {
        let gates = match project.build_tool.toolchain() {
            Toolchain::Node => match self.setup(project) {
                Ok(setup) => node::preset_gates(project, self.node_tools(setup, project, Some(preset)).test_gate, preset),
                Err(_) => Vec::new(),
            },
            Toolchain::Jvm => jvm::preset_gates(preset, project.framework),
            Toolchain::Rust => rust::preset_gates(preset),
            Toolchain::Dotnet => dotnet::preset_gates(preset),
            Toolchain::Swift => swift::preset_gates(project.build_tool == BuildTool::Xcode),
            _ => python::preset_gates(preset, project.framework),
        };
        gates.iter().map(|gate| (*gate).to_owned()).collect()
    }

    /// The gate ids a preset selects, without those the toolchain cannot run, with the explicit
    /// ones after them.
    pub fn preset_gates(&self, preset: Preset, project: &Project, explicit: &[String]) -> Result<Vec<String>, String> {
        if preset == Preset::Agent && !has_layer_rules(project) {
            return Err(format!("agent is not available yet for {} projects; it supports Java, Kotlin, TypeScript, JavaScript, Python and Swift projects; use --preset standard.", project.build_tool.display_name()));
        }
        let mut gates = self.toolchain_preset_gates(project, preset);
        let omitted: Vec<String> = self.setup(project)?.omissions(project, &gates).into_iter().map(|omission| omission.gate).collect();
        gates.retain(|gate| !omitted.contains(gate));
        if preset == Preset::Agent {
            gates.extend(["vulnerabilities", "license", "dependency-trust"].map(str::to_owned));
        }
        if self.tracked_openapi_spec(project) {
            let count = if Preset::strict_gates(Some(preset)) { OPENAPI_GATES.len() } else { 2 };
            gates.extend(OPENAPI_GATES[..count].iter().map(|gate| (*gate).to_owned()).filter(|gate| !gates.contains(gate)).collect::<Vec<_>>());
        }
        // every preset brings both of its own accord
        for gate in explicit.iter().filter(|gate| !["ward", WARD_FORMAT].contains(&gate.as_str())) {
            if !gates.contains(gate) {
                gates.push(gate.clone());
            }
        }
        Ok(gates)
    }

    /// The configured gates in ward.toml order: the selection, then ward-format.
    /// The selected gate `id` as the preset configures it, or why it cannot be selected.
    pub fn chosen_gate(&self, project: &Project, selection: &InitSelection, id: &str) -> Result<GateOption, String> {
        let offered = self.gate(project, id)?;
        Ok(self.catalog(project, selection.preset)?.into_iter().find(|gate| gate.id == id).unwrap_or(offered))
    }

    pub fn selected_gates(&self, project: &Project, selection: &InitSelection) -> Result<Vec<GateOption>, String> {
        let mut gates = selection.gates.iter().map(|id| self.chosen_gate(project, selection, id)).collect::<Result<Vec<_>, _>>()?;
        gates.push(GateOption::native(WARD_FORMAT, ""));
        match self.crap_setup(self.setup(project)?, project) {
            Some(setup) => crap::place(gates, &setup),
            None => Ok(gates),
        }
    }
}

/// The members of a Turborepo workspace: their gates, scripts and files.
impl InitService {
    /// A Node project's tools; a Turborepo root tests with its members' most common runner.
    fn node_tools<'a>(&self, setup: &dyn ToolchainSetup, project: &'a Project, preset: Option<Preset>) -> NodeTools<'a> {
        let mut tools = node::tools(setup, project, preset);
        if project.task_runner == TaskRunner::Turbo {
            tools.test_gate = turbo::test_gate(&turbo::members(setup, project, preset), tools.test_gate);
        }
        tools
    }

    fn members(&self, project: &Project, preset: Option<Preset>) -> Result<Vec<Member>, String> {
        Ok(turbo::members(self.setup(project)?, project, preset))
    }

    /// The member scripts a run would replace, as `<member> <script>: <current> -> <proposed>`.
    pub fn script_replacements(&self, project: &Project, selection: &InitSelection) -> Result<Vec<String>, String> {
        let members = self.members(project, selection.preset)?;
        Ok(members.iter().flat_map(|member| member.changed().into_iter().filter_map(|(name, current, proposed)| Some(format!("{} {name}: {} -> {proposed}", member.workspace.name, current?)))).collect())
    }

    /// The plan lines of a Turborepo workspace: each member's build, files and scripts, then the
    /// root's new tasks.
    fn plan_workspace(&self, project: &Project, selection: &InitSelection, gates: &[GateOption], approved: bool) -> Result<Vec<PlannedFileChange>, String> {
        if project.task_runner != TaskRunner::Turbo {
            return Ok(Vec::new());
        }
        let setup = self.setup(project)?;
        let mut changes = Vec::new();
        for member in self.members(project, selection.preset)? {
            let member_project = &member.workspace.project;
            changes.extend(setup.plan_build(member_project, &member.gates, selection.preset, &mut |_| approved)?);
            changes.extend(self.rule_files(member_project, selection.preset, &member.gates).iter().map(|(target, action)| PlannedFileChange { file: target.file().to_path_buf(), action: *action, details: detail(target) }));
            let details: Vec<String> = member.changed().into_iter().map(|(name, current, _)| if current.is_some() { format!("replace {name} script (requires approval)") } else { format!("add script {name}") }).collect();
            if !details.is_empty() {
                changes.push(PlannedFileChange { file: member_project.root.join("package.json"), action: FileAction::Modify, details });
            }
        }
        let defined = setup.defined_tasks(project);
        let details: Vec<String> = turbo::tasks(gates).into_iter().filter(|task| !defined.contains(task)).map(|task| format!("add task {task}")).collect();
        if !details.is_empty() {
            changes.push(PlannedFileChange { file: project.root.join("turbo.json"), action: FileAction::Modify, details });
        }
        Ok(changes)
    }

    /// Writes each member's build and files, then the scripts and tasks; returns the kept scripts.
    fn apply_workspace(&self, project: &Project, selection: &InitSelection, gates: &[GateOption], applied: &mut Applied, approve: Approval) -> Result<Vec<String>, String> {
        if project.task_runner != TaskRunner::Turbo {
            return Ok(Vec::new());
        }
        let setup = self.setup(project)?;
        let members = self.members(project, selection.preset)?;
        for member in &members {
            let build = setup.apply_build(&member.workspace.project, &member.gates, selection.preset, &mut *approve)?;
            applied.members.extend(build.restore);
            self.write_rule_files(&member.workspace.project, selection.preset, &member.gates, &mut applied.members, &mut Vec::new())?;
        }
        let scripts: Vec<_> = members.iter().map(Member::to_scripts).collect();
        let (restore, kept) = setup.apply_workspace(project, &scripts, &turbo::tasks(gates), selection.replace_scripts)?;
        applied.members.extend(restore);
        Ok(kept)
    }
}

/// What init tells the user and refuses before it plans: notes, architecture and integrations.
impl InitService {
    /// Whether Git tracks an OpenAPI spec, for which a preset adds the OpenAPI gates.
    pub fn tracked_openapi_spec(&self, project: &Project) -> bool {
        self.environment.openapi_spec(&project.root).is_some()
    }

    /// How to export a FastAPI app's document, which it serves at `/openapi.json`; Ward does not
    /// run it.
    fn fastapi_export(&self, project: &Project) -> String {
        let target = self.environment.fastapi_app(&project.root).unwrap_or_else(|| "<module>:<app>".to_owned());
        let (module, attribute) = target.split_once(':').unwrap_or((&target, ""));
        format!(" For a FastAPI app, export its document to openapi.json with: python -c \"import json; from {module} import {attribute}; print(json.dumps({attribute}.openapi()))\" > openapi.json")
    }

    /// The notes of the plan's ward.toml line and of the result's warnings.
    fn notes(&self, project: &Project, selection: &InitSelection) -> Result<Vec<String>, String> {
        let preset = selection.preset;
        let mut notes = Vec::new();
        if project.framework.serves_http() && !self.tracked_openapi_spec(project) {
            notes.push(format!("The {} project serves HTTP.{NO_SPEC_NOTE}", project.framework.display_name()));
        }
        let setup = self.setup(project)?;
        if has_layer_rules(project) && !layered(project, &selection.architecture) {
            notes.push(NO_LAYERS.to_owned());
        }
        notes.extend(setup.notes(project, preset));
        if Preset::strict_gates(preset) && self.catalog(project, preset)?.iter().any(|gate| gate.id == "coverage" && !gate.settings.iter().any(|(key, _)| key == "minimum-branches")) {
            notes.push(NO_BRANCH_MINIMUM.to_owned());
        }
        let skipped = setup.skipped_modules(project);
        if !skipped.is_empty() {
            notes.push(format!("{SKIPPED_MODULES}{}.", skipped.join(", ")));
        }
        notes.extend(self.shared_directory_note(project));
        if let Some(preset) = preset {
            notes.extend(setup.omissions(project, &self.toolchain_preset_gates(project, preset)).iter().map(|omission| omission.note()));
        }
        Ok(notes)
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
        let (from, forbidden) = if layered(project, &selection.architecture) { layers(&selection.architecture, project.framework == Framework::FastApi) } else { (Vec::new(), Vec::new()) };
        let (cycle_roots, independence) = if Preset::architecture_cycles(selection.preset) { self.setup(project)?.architecture(project, &selection.architecture)? } else { (Vec::new(), Vec::new()) };
        Ok(WardArchitecture { from, forbidden, cycle_roots, independence })
    }
}

/// The plan: the file changes that a selection would make.
impl InitService {
    fn adapters(&self, selection: &InitSelection) -> Vec<&dyn AgentIntegration> {
        selection.integrations.iter().filter_map(|id| self.integrations.iter().find(|adapter| adapter.id() == id).map(AsRef::as_ref)).collect()
    }

    fn request(project: &Project, adapter: &dyn AgentIntegration, prompt_hook: bool) -> IntegrationRequest {
        IntegrationRequest { prompt_hook, ..IntegrationRequest::install() }.for_project(&project.install_path(adapter.installs_at_repository_root()))
    }

    /// The files a run would change, in the order 0.12.x lists them.
    /// `approved` answers every version update of a declared tool, as `--yes` does.
    pub fn plan(&self, project: &Project, selection: &InitSelection, approved: bool) -> Result<Vec<PlannedFileChange>, String> {
        Self::validate_integrations(&selection.integrations)?;
        let gates = self.selected_gates(project, selection)?;
        let architecture = self.architecture(project, selection)?;
        let file = project.root.join(CONFIGURATION);
        let action = match self.files.read(&file) {
            None => FileAction::Create,
            Some(existing) if configuration(&gates, selection.preset, project, &architecture, false) == existing => FileAction::Unchanged,
            Some(_) => FileAction::Modify,
        };
        let mut changes = vec![PlannedFileChange { file, action, details: self.notes(project, selection)? }];
        for adapter in self.adapters(selection) {
            changes.extend(adapter.plan(project.install_root(adapter.installs_at_repository_root()), &Self::request(project, adapter, selection.agent_files.prompt_hook))?);
        }
        if selection.quality_hooks {
            changes.extend(self.hooks.plan(project, &HookPlacement::default()));
        }
        changes.extend(self.plan_workspace(project, selection, &gates, approved)?);
        changes.extend(self.setup(project)?.plan_build(project, &gates, selection.preset, &mut |_| approved)?);
        let rule_files = self.rule_files(project, selection.preset, &gates);
        changes.extend(rule_files.iter().map(|(target, action)| PlannedFileChange { file: target.file().to_path_buf(), action: *action, details: detail(target) }));
        for section in self.owned_sections(project, selection, &gates)? {
            changes.push(self.sections.plan(&section)?);
        }
        if self.files.read(&project.root.join(EDITORCONFIG)).is_some() {
            changes.push(PlannedFileChange { file: project.root.join(EDITORCONFIG), action: FileAction::PreserveUserOwned, details: vec!["Ward formats with this .editorconfig; init leaves it byte for byte, and keys it leaves unset use Ward's defaults.".to_owned()] });
        }
        if selection.architecture_chosen && self.files.read(&project.root.join(ARCHITECTURE_FILE)).is_some() {
            changes.push(PlannedFileChange { file: project.root.join(ARCHITECTURE_FILE), action: FileAction::PreserveUserOwned, details: vec!["Your architecture rules; init wrote or found this file and never changes it, so edit it by hand if the style changed.".to_owned()] });
        }
        Ok(changes)
    }

    /// The tool config files and `ward-rules.toml`, each with what init does to it.
    fn rule_files(&self, project: &Project, preset: Option<Preset>, gates: &[GateOption]) -> Vec<(ConfigTarget, FileAction)> {
        let mut targets = self.setup(project).map(|setup| setup.config_targets(project, preset, gates)).unwrap_or_default();
        let build_policy = gates.iter().any(|gate| gate.id == "build-policy");
        targets.push(ConfigTarget::Write { file: project.root.join("ward-rules.toml"), content: ward_rules(preset, project, build_policy) });
        targets
            .into_iter()
            .map(|target| {
                let action = match &target {
                    ConfigTarget::Keep { .. } => FileAction::PreserveUserOwned,
                    ConfigTarget::Remove { .. } => FileAction::Remove,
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

    fn owned_sections(&self, project: &Project, selection: &InitSelection, gates: &[GateOption]) -> Result<Vec<OwnedSection>, String> {
        let mut sections = Vec::new();
        if let Some(provider) = &selection.ci {
            ci::validate(provider)?;
            let setup = self.setup(project)?;
            let manifest = setup.package_manifest(&project.root);
            let facts = ci::Facts { version: &self.version, package_manager: manifest.package_manager.as_deref(), runtime_jdk: setup.runtime_jdk(project) };
            sections.push(ci::workflow(project, gates, &facts));
        }
        sections.push(OwnedSection { file: project.root.join(".gitignore"), begin: GITIGNORE_BEGIN.to_owned(), end: GITIGNORE_END.to_owned(), body: gitignore(project, gates), whole_file: false });
        if selection.agent_files.rules {
            let owned: Vec<String> = self.rule_files(project, selection.preset, gates).into_iter().filter(|(_, action)| *action == FileAction::PreserveUserOwned).map(|(target, _)| relative(&project.root, target.file())).collect();
            sections.push(agent_rules::section(project, gates, selection.preset, &owned));
        }
        if gates.iter().any(|gate| gate.id == WARD_FORMAT) && self.files.read(&project.root.join(EDITORCONFIG)).is_none() {
            sections.push(OwnedSection { file: project.root.join(EDITORCONFIG), begin: EDITORCONFIG_BEGIN.to_owned(), end: EDITORCONFIG_END.to_owned(), body: editorconfig(&project.languages), whole_file: true });
        }
        let file = project.root.join(ARCHITECTURE_FILE);
        if selection.architecture_chosen && self.files.read(&file).is_none() {
            let boundary = if layered(project, &selection.architecture) { layers(&selection.architecture, project.framework == Framework::FastApi) } else { (Vec::new(), Vec::new()) };
            sections.push(OwnedSection { file, begin: ARCHITECTURE_BEGIN.to_owned(), end: ARCHITECTURE_END.to_owned(), body: architecture_file(&selection.architecture, &boundary), whole_file: true });
        }
        Ok(sections)
    }
}

/// Applying the plan, and undoing it when a step fails.
impl InitService {
    /// Writes every file of the plan and ward.toml; a failure restores what the run changed.
    pub fn initialize(&self, project: &Project, selection: &InitSelection, overwrite: bool, approve: Approval) -> Result<InitResult, String> {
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
        let outcome = self.apply(project, selection, &gates, &mut applied, approve).and_then(|mut result| {
            let architecture = self.architecture(project, selection)?;
            self.files.write(&file, &configuration(&gates, selection.preset, project, &architecture, selection.agent_files.prompt_hook))?;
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
                // The CLI writes 0.12.x's rollback warning itself, with the Java logger name.
                log::info!("event=initialization-rollback status=applied");
                if let Some(original) = original {
                    undo("restore", self.files.restore(&file, Some(&original)));
                }
                Err(message)
            }
        }
    }

    fn apply(&self, project: &Project, selection: &InitSelection, gates: &[GateOption], applied: &mut Applied, approve: Approval) -> Result<InitResult, String> {
        let mut result = InitResult::default();
        for adapter in self.adapters(selection) {
            let mut installed = adapter.integrate(project.install_root(adapter.installs_at_repository_root()), &Self::request(project, adapter, selection.agent_files.prompt_hook))?;
            installed.capabilities = adapter.capabilities().to_vec();
            applied.integrations.push((adapter.id().to_owned(), installed.status));
            let conflict = installed.status == IntegrationStatus::Conflict;
            result.integrations.push(installed);
            if conflict {
                return Err(format!("Cannot initialize {}: selected integration conflicts with user-owned content.", project.root.display()));
            }
        }
        if selection.quality_hooks {
            // 0.12.x installs the hooks without listing them among the results.
            applied.hooks = Some(self.hooks.apply(project, &HookPlacement::default())?);
        }
        let kept = self.apply_workspace(project, selection, gates, applied, &mut *approve)?;
        let build = self.setup(project)?.apply_build(project, gates, selection.preset, approve)?;
        result.tools_heading.clone_from(&build.heading);
        result.tools.clone_from(&build.tools);
        result.warnings.clone_from(&build.warnings);
        applied.build = Some(build);
        result.warnings.extend(self.notes(project, selection)?);
        result.warnings.extend(kept);
        self.write_rule_files(project, selection.preset, gates, &mut applied.rule_files, &mut result.preserved)?;
        for section in self.owned_sections(project, selection, gates)? {
            let change = self.sections.apply(&section)?;
            if change.changed {
                result.sections.push(change.file.clone());
            }
            applied.sections.push(change);
        }
        Ok(result)
    }

    /// Writes the tool config files and `ward-rules.toml`, recording what to restore and keep.
    fn write_rule_files(&self, project: &Project, preset: Option<Preset>, gates: &[GateOption], restore: &mut Vec<(PathBuf, Option<String>)>, preserved: &mut Vec<PathBuf>) -> Result<(), String> {
        for (target, action) in self.rule_files(project, preset, gates) {
            match (target, action) {
                (ConfigTarget::Write { file, content }, FileAction::Create | FileAction::Modify) => {
                    restore.push((file.clone(), self.files.read(&file)));
                    self.files.write(&file, &content)?;
                }
                (ConfigTarget::Remove { file, .. }, FileAction::Remove) if file.is_dir() => self.files.remove_tree(&file)?,
                (ConfigTarget::Remove { file, .. }, FileAction::Remove) => {
                    restore.push((file.clone(), self.files.read(&file)));
                    self.files.restore(&file, None)?;
                }
                // 0.12.x shows a kept file's detail in the plan only.
                (target, FileAction::PreserveUserOwned) => preserved.push(target.file().to_path_buf()),
                _ => {}
            }
        }
        Ok(())
    }

    fn rollback(&self, project: &Project, applied: &Applied) {
        for change in applied.sections.iter().rev() {
            undo("section-rollback", self.sections.rollback(change));
        }
        for (file, original) in applied.rule_files.iter().rev() {
            undo("restore", self.files.restore(file, original.as_deref()));
        }
        for (file, original) in applied.build.iter().flat_map(|build| build.restore.iter()) {
            undo("restore", self.files.restore(file, original.as_deref()));
        }
        for (file, original) in applied.members.iter().rev() {
            undo("restore", self.files.restore(file, original.as_deref()));
        }
        if let Some(change) = &applied.hooks {
            self.hooks.rollback(change);
        }
        for (id, status) in &applied.integrations {
            if *status != IntegrationStatus::Changed {
                continue;
            }
            if let Some(adapter) = self.integrations.iter().find(|adapter| adapter.id() == id) {
                let request = IntegrationRequest::removal().for_project(&project.install_path(adapter.installs_at_repository_root()));
                undo("integration-removal", adapter.integrate(project.install_root(adapter.installs_at_repository_root()), &request));
            }
        }
    }
}

/// Names a failed undo step on the debug log: a rollback goes on with the steps that remain.
fn undo<T>(step: &str, result: Result<T, String>) {
    if let Err(error) = result {
        log::debug!("event=initialization-undo-failed step={step} error={error}");
    }
}

/// The body of the Ward-owned `.gitignore` section.
fn gitignore(project: &Project, gates: &[GateOption]) -> String {
    let has = |ids: &[&str]| gates.iter().any(|gate| ids.contains(&gate.id.as_str()));
    match project.build_tool.toolchain() {
        Toolchain::Python => ".ward/reports/\nmutants/\n.coverage\n.ward/cache/\n".to_owned(),
        Toolchain::Rust => ".ward/reports/\nmutants.out/\nmutants.out.old/\n.ward/cache/\n".to_owned(),
        Toolchain::Dotnet => ".ward/reports/\n.ward/stryker/\nbin/\nobj/\n.ward/cache/\n".to_owned(),
        Toolchain::Swift => ".ward/reports/\n.ward/cache/\n".to_owned(),
        // Ward's formatter and analysis skip ignored files, so only the reports of these gates are listed.
        Toolchain::Node => {
            let coverage = if has(&[node::VITEST, node::JEST, node::BUN_TEST]) { "coverage/\n" } else { "" };
            let turbo = if project.task_runner == TaskRunner::Turbo { ".turbo/\n" } else { "" };
            let stryker = if has(&["stryker"]) { ".stryker-tmp/\nreports/mutation/\n" } else { "" };
            format!(".ward/reports/\n{coverage}{turbo}{stryker}.ward/cache/\n")
        }
        _ => ".ward/cache/\n".to_owned(),
    }
}

/// Whether the `ward` gate has layer tables at all; Rust and C# rules have none, nor an agent preset.
fn has_layer_rules(project: &Project) -> bool {
    !matches!(project.build_tool.toolchain(), Toolchain::Rust | Toolchain::Dotnet)
}

/// Whether init writes the layer tables of `style`. The hexagonal and clean styles name their own
/// folders and the user chose them; the default layered style names controller and repository, which
/// init knows only for JVM sources and the FastAPI layout.
fn layered(project: &Project, style: &str) -> bool {
    has_layer_rules(project) && (style != "layered" || project.framework == Framework::FastApi || project.build_tool.toolchain() == Toolchain::Jvm || project.languages.iter().any(|language| matches!(language, Language::Java | Language::Kotlin)))
}

const NO_LAYERS: &str = "No layers table was written: init knows no conventional layer folders for this project, so it names none. Add [[checks.ward.layers]] to ward.toml with your own folders, or rules in ward-architecture.toml.";

fn detail(target: &ConfigTarget) -> Vec<String> {
    match target {
        ConfigTarget::Keep { detail: Some(detail), .. } | ConfigTarget::Remove { detail, .. } => vec![detail.clone()],
        _ => Vec::new(),
    }
}

/// The relative path a plan line shows.
pub fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root).unwrap_or(file).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::init::ConfigurationStorage;
    use std::cell::RefCell;

    /// What the fake ports were asked to do, in order.
    #[derive(Clone, Default)]
    struct Journal(Rc<RefCell<Vec<String>>>);

    impl Journal {
        fn record(&self, entry: String) {
            self.0.borrow_mut().push(entry);
        }

        fn entries(&self) -> Vec<String> {
            self.0.borrow().clone()
        }
    }

    struct FakeSetup(Journal);

    impl ToolchainSetup for FakeSetup {
        fn runner_available(&self, _: &Project) -> bool {
            true
        }
        fn plan_build(&self, _: &Project, _: &[GateOption], _: Option<Preset>, _: Approval) -> Result<Vec<PlannedFileChange>, String> {
            Ok(Vec::new())
        }
        fn apply_build(&self, _: &Project, _: &[GateOption], _: Option<Preset>, _: Approval) -> Result<BuildFileChange, String> {
            self.0.record("build.apply".to_owned());
            Ok(BuildFileChange { restore: vec![(PathBuf::from("/p/Cargo.toml"), Some("old build".to_owned()))], ..BuildFileChange::default() })
        }
        fn architecture(&self, _: &Project, _: &str) -> Result<(Vec<String>, Vec<String>), String> {
            Ok((Vec::new(), Vec::new()))
        }
    }

    struct FakeEnvironment;

    impl InitEnvironment for FakeEnvironment {
        fn openapi_spec(&self, _: &Path) -> Option<String> {
            None
        }
        fn fastapi_app(&self, _: &Path) -> Option<String> {
            None
        }
        fn has_release_tag(&self, _: &Path) -> bool {
            false
        }
    }

    struct FakeFiles(Journal);

    impl ConfigurationStorage for FakeFiles {
        fn read(&self, _: &Path) -> Option<String> {
            None
        }
    }

    impl InitFiles for FakeFiles {
        fn write(&self, file: &Path, _: &str) -> Result<(), String> {
            self.0.record(format!("write {}", shown(file)));
            Ok(())
        }
        fn restore(&self, file: &Path, original: Option<&str>) -> Result<(), String> {
            self.0.record(format!("restore {} {original:?}", shown(file)));
            Ok(())
        }
        fn remove_tree(&self, _: &Path) -> Result<(), String> {
            Ok(())
        }
    }

    /// Applies every section but the editorconfig one, and fails the undo with `undo_error`.
    struct FakeSections {
        journal: Journal,
        undo_error: Option<&'static str>,
    }

    impl OwnedSectionGeneration for FakeSections {
        fn plan(&self, _: &OwnedSection) -> Result<PlannedFileChange, String> {
            Err("not planned".to_owned())
        }
        fn apply(&self, section: &OwnedSection) -> Result<OwnedSectionChange, String> {
            if section.file.ends_with(EDITORCONFIG) {
                return Err("editorconfig refused".to_owned());
            }
            self.journal.record(format!("section.apply {}", section.file.display()));
            Ok(OwnedSectionChange { file: section.file.clone(), existed: false, previous: String::new(), changed: true })
        }
        fn rollback(&self, change: &OwnedSectionChange) -> Result<(), String> {
            self.journal.record(format!("section.rollback {}", shown(&change.file)));
            self.undo_error.map_or(Ok(()), |error| Err(error.to_owned()))
        }
    }

    struct FakeAgent(Journal);

    impl AgentIntegration for FakeAgent {
        fn id(&self) -> &'static str {
            "claude-code"
        }
        fn integrate(&self, _: &Path, request: &IntegrationRequest) -> Result<IntegrationResult, String> {
            self.0.record(format!("agent.integrate remove={}", request.remove));
            Ok(IntegrationResult::new(IntegrationStatus::Changed, Vec::new(), "done"))
        }
        fn plan(&self, _: &Path, _: &IntegrationRequest) -> Result<Vec<PlannedFileChange>, String> {
            Ok(Vec::new())
        }
    }

    struct FakeHooks(Journal);

    impl QualityHooks for FakeHooks {
        fn plan(&self, _: &Project, _: &HookPlacement) -> Vec<PlannedFileChange> {
            Vec::new()
        }
        fn apply(&self, _: &Project, _: &HookPlacement) -> Result<HookChange, String> {
            self.0.record("hooks.apply".to_owned());
            Ok(HookChange { result: IntegrationResult::new(IntegrationStatus::Changed, Vec::new(), "hooks"), snapshots: Vec::new(), hooks_path: None })
        }
        fn remove(&self, _: &Project, _: bool) -> Result<IntegrationResult, String> {
            Err("not removed".to_owned())
        }
        fn hooks_path(&self, _: &Project) -> Option<String> {
            None
        }
        fn rollback(&self, _: &HookChange) {
            self.0.record("hooks.rollback".to_owned());
        }
    }

    struct NoDiscovery;

    impl ProjectDiscovery for NoDiscovery {
        fn nested(&self, _: &Path) -> Vec<Project> {
            Vec::new()
        }
    }

    fn service(journal: &Journal, undo_error: Option<&'static str>) -> InitService {
        let agents: Rc<[Box<dyn AgentIntegration>]> = Rc::from(vec![Box::new(FakeAgent(journal.clone())) as Box<dyn AgentIntegration>]);
        InitService::new(
            vec![(Toolchain::Rust, Box::new(FakeSetup(journal.clone())))],
            Box::new(FakeEnvironment),
            Box::new(FakeFiles(journal.clone())),
            Box::new(FakeSections { journal: journal.clone(), undo_error }),
            agents,
            Box::new(FakeHooks(journal.clone())),
            Rc::new(NoDiscovery),
        )
    }

    /// The path with `/` separators, so the journal reads the same on Windows.
    fn shown(path: &Path) -> String {
        path.display().to_string().replace('\\', "/")
    }

    /// A run that installs every kind of change and fails on the last section.
    fn failing_run(undo_error: Option<&'static str>) -> (Result<InitResult, String>, Vec<String>) {
        let journal = Journal::default();
        let project = Project::new(PathBuf::from("/p"), Language::Rust, BuildTool::Cargo, Framework::None);
        let selection = InitSelection {
            preset: None,
            gates: Vec::new(),
            integrations: vec!["claude-code".to_owned()],
            architecture: "layered".to_owned(),
            quality_hooks: true,
            ci: None,
            architecture_chosen: false,
            agent_files: crate::domain::init::AgentFiles { rules: true, prompt_hook: false },
            replace_scripts: false,
        };
        let outcome = service(&journal, undo_error).initialize(&project, &selection, false, &mut |_| true);
        (outcome, journal.entries())
    }

    #[test]
    fn a_failed_run_undoes_every_change_it_made_in_reverse_order() {
        let (outcome, entries) = failing_run(None);
        assert_eq!(outcome.unwrap_err(), "editorconfig refused");
        let undone: Vec<&str> = entries.iter().map(String::as_str).skip_while(|entry| *entry != "section.rollback /p/AGENTS.md").collect();
        assert_eq!(
            undone,
            [
                "section.rollback /p/AGENTS.md",
                "section.rollback /p/.gitignore",
                "restore /p/ward-rules.toml None",
                "restore /p/Cargo.toml Some(\"old build\")",
                "hooks.rollback",
                "agent.integrate remove=true",
            ]
        );
        assert!(entries.contains(&"agent.integrate remove=false".to_owned()));
        assert!(entries.contains(&"write /p/ward-rules.toml".to_owned()));
    }

    #[test]
    fn a_failed_undo_step_does_not_stop_the_rest_of_the_rollback() {
        let (outcome, entries) = failing_run(Some("section-undo-refused"));
        assert!(outcome.is_err());
        assert_eq!(entries.last().map(String::as_str), Some("agent.integrate remove=true"));
    }
}
