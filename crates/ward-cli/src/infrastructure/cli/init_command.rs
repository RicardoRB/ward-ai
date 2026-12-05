//! `ward init` without the wizard: resolves the selection from the options, prints the gates and,
//! with `--dry-run` or a conflict, the plan, then writes the files as 0.12.x does. This build
//! configures Python projects; other toolchains and the options that write other files say so.

use super::args::InitArgs;
use super::check_command::{Environment, Services};
use super::emit;
use super::integrate_command::directory;
use crate::application::init::service::{relative, InitResult, InitService, NO_INTEGRATION};
use crate::application::init::targets::{self, Finder, Unresolved};
use crate::domain::agent::{agent_ids, FileAction, PlannedFileChange, PROMPT_HOOK_IDS};
use crate::application::agent::Console;
use crate::domain::init::compatibility::Finding;
use crate::domain::init::hooks::HookPlacement;
use crate::domain::init::{InitSelection, Preset};
use crate::domain::paths;
use crate::domain::project::{BuildTool, Project};
use std::io::Write;
use std::path::Path;

const OK: i32 = 0;
const ERROR: i32 = 2;
const DEFAULT_ARCHITECTURE: &str = "layered";
const NO_GATES: &str = "In non-interactive mode pass --preset or --gate, or --yes to accept defaults.";
const WIZARD_START: &str = "Step 1 of 4\nSelect quality preset: 1) standard  2) strict  3) custom\nChoose a preset [1-3, Enter=1]: ";
const ROLLBACK: &str = "[WARNING] dev.ward.application.init.InitService: event=initialization-rollback status=applied\n";
const DETAIL_INDENT: &str = "               ";

pub fn run(args: &InitArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let base = directory(env, args.directory.as_deref());
    let service = &services.init;
    let mut projects = match targets(args, &base, services, out) {
        Ok(projects) => projects,
        Err(message) => return fail(err, &message),
    };
    projects.iter_mut().for_each(|project| project.xcode_scheme.clone_from(&args.scheme));
    if args.remove_quality_hooks {
        return remove_hooks(service, &projects, args.dry_run, out, err);
    }
    let console = services.agents.console.as_ref();
    let setup_given = args.preset.is_some() || !args.gates.is_empty() || !args.integrations.is_empty() || args.ci.is_some() || args.agent_rules || args.architecture.is_some();
    let hooks_asked = args.quality_hooks || args.shared_hooks.is_some();
    if hooks_asked && !setup_given && !args.overwrite && projects.iter().all(|project| service.configuration_exists(project)) {
        return finish_hooks(run_hooks(service, &projects.iter().collect::<Vec<_>>(), args, console, out), err);
    }
    let several = projects.len() > 1;
    let mut chosen: Vec<(Project, InitSelection)> = Vec::new();
    for project in projects {
        if several {
            emit(out, &format!("Project {}:\n", project.root.display()));
        }
        if service.configuration_exists(&project) && !args.overwrite {
            emit(out, "Kept existing ward.toml. No changes were made.\n");
            continue;
        }
        let earlier = chosen.iter().find(|(known, _)| known.build_tool.toolchain() == project.build_tool.toolchain()).map(|(_, selection)| selection.clone());
        let selection = match earlier.map_or_else(|| selection(args, &project, service, console.interactive(), out), Ok) {
            Ok(selection) => selection,
            Err(message) => return fail(err, &message),
        };
        report_gates(service, &project, &selection, out);
        chosen.push((project, selection));
    }
    let Some((_, selection)) = chosen.first() else { return OK };
    report_prompt_hook(selection, out);
    let exit = match chosen.as_slice() {
        [(project, selection)] => run_one(project, selection.clone(), args, service, console, out, err),
        _ => run_all(&chosen, &base, args, service, console, out, err),
    };
    if exit != OK || args.shared_hooks.is_none() {
        return exit;
    }
    finish_hooks(run_hooks(service, &chosen_projects(&chosen), args, console, out), err)
}

/// The projects to configure, or why there are none.
fn targets(args: &InitArgs, base: &Path, services: &Services, out: &mut dyn Write) -> Result<Vec<Project>, String> {
    let service = &services.init;
    let not_found = || format!("No supported project detected in {}.", args.directory.as_deref().unwrap_or_else(|| Path::new(".")).display());
    let supported = |project: &Project| unsupported(service, project).is_none() && service.handles(project);
    let detect = |dir: &Path| services.check.find_project(dir);
    let discover = |dir: &Path| service.discover(dir);
    let finder = Finder { detect: &detect, discover: &discover, supported: &supported };
    let found = match targets::resolve(&finder, base, &args.projects) {
        Ok(found) => found,
        Err(Unresolved::Message(message)) => return Err(message),
        Err(Unresolved::NotFound { containing }) => return Err(containing.filter(|project| project.build_tool != BuildTool::None).and_then(|project| unsupported(service, &project)).unwrap_or_else(not_found)),
    };
    let ids: Vec<String> = found.projects.iter().map(|candidate| targets::display(base, &candidate.project.root)).collect();
    if found.choice_required {
        let options: Vec<String> = ids.iter().map(|id| format!("--project {id}")).collect();
        return Err(format!("Found several Maven or Gradle projects. Choose them with --project: {}. No files were changed.", options.join(" ")));
    }
    if found.discovered {
        emit(out, &format!("Discovered project {}.\n", ids[0]));
    }
    Ok(found.projects.into_iter().map(|candidate| candidate.project).collect())
}

/// Why init does not configure the project's toolchain, if it does not.
fn unsupported(service: &InitService, project: &Project) -> Option<String> {
    if matches!(project.build_tool, BuildTool::Pdm | BuildTool::Hatch | BuildTool::Tuist | BuildTool::XcodeGen | BuildTool::Go) {
        return Some(format!("Ward init supports Maven, Gradle, TypeScript, JavaScript, Python (uv, Poetry, pip), Rust (Cargo), Swift (SwiftPM, Xcode) and C# (.NET) projects; {} projects are not supported yet.", project.build_tool.display_name()));
    }
    (!service.supports(project)).then(|| format!("ward init in the Rust build configures Python, Maven, Gradle, Cargo, .NET, Swift and Node projects only so far; use Ward 0.12.x for this {} project.", project.build_tool.display_name()))
}

fn chosen_projects(chosen: &[(Project, InitSelection)]) -> Vec<&Project> {
    chosen.iter().map(|(project, _)| project).collect()
}

fn remove_hooks(service: &InitService, projects: &[Project], dry_run: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    for project in projects {
        match service.remove_quality_hooks(project, dry_run) {
            Ok(result) => {
                let files: String = if dry_run { result.changed.iter().map(|file| format!("  {file}\n")).collect() } else { String::new() };
                emit(out, &format!("{}\n{files}", result.message));
            }
            Err(message) => return fail(err, &message),
        }
    }
    OK
}

/// Plans one project, prints the plan for `--dry-run` or a conflict, then writes the files.
fn run_one(project: &Project, mut selection: InitSelection, args: &InitArgs, service: &InitService, console: &dyn Console, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let plan = match service.plan(project, &selection, args.yes || args.accept_compatibility_updates) {
        Ok(plan) => plan,
        Err(message) => return fail(err, &message),
    };
    let conflicts: Vec<&PlannedFileChange> = plan.iter().filter(|change| change.action == FileAction::Conflict).collect();
    if args.dry_run || !conflicts.is_empty() {
        emit(out, &plan_text(&project.root, &plan));
    }
    if !conflicts.is_empty() && !args.dry_run {
        let reasons: Vec<String> = conflicts.iter().map(|change| if change.details.is_empty() { relative(&project.root, &change.file) } else { change.details.join("; ") }).collect();
        return fail(err, &format!("Cannot initialize {}: the selected changes conflict with user-owned content ({}). No files were changed.", project.root.display(), reasons.join(", ")));
    }
    if args.dry_run {
        return OK;
    }
    if !selection.replace_scripts {
        match service.script_replacements(project, &selection) {
            Ok(replacements) if !replacements.is_empty() => selection.replace_scripts = confirm_replacements(&replacements, console, out),
            Ok(_) => {}
            Err(message) => return fail(err, &message),
        }
    }
    let mut approve = |finding: &Finding| args.yes || args.accept_compatibility_updates || confirm_update(finding, console, out);
    match service.initialize(project, &selection, args.overwrite, &mut approve) {
        Ok(result) => {
            emit(out, &result_text(&result));
            OK
        }
        Err(message) => {
            emit(err, ROLLBACK);
            fail(err, &message)
        }
    }
}

/// Plans every project, prints one grouped plan for `--dry-run` or a conflict, asks once about
/// member scripts, then configures the projects in order; a failure names those already done.
fn run_all(chosen: &[(Project, InitSelection)], base: &Path, args: &InitArgs, service: &InitService, console: &dyn Console, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let approved = args.yes || args.accept_compatibility_updates;
    let mut plans = Vec::new();
    for (project, selection) in chosen {
        match service.plan(project, selection, approved) {
            Ok(plan) => plans.push(plan),
            Err(message) => return fail(err, &message),
        }
    }
    let conflict = plans.iter().flatten().any(|change| change.action == FileAction::Conflict);
    if args.dry_run || conflict {
        emit(out, &multi_plan_text(&chosen_projects(chosen), &plans, base));
    }
    if args.dry_run {
        return OK;
    }
    if conflict {
        return fail(err, "Cannot initialize: the selected changes conflict with user-owned content. No files were changed.");
    }
    let mut replacements = Vec::new();
    for (project, selection) in chosen {
        match service.script_replacements(project, selection) {
            Ok(found) => replacements.extend(found),
            Err(message) => return fail(err, &message),
        }
    }
    let replace = args.yes || args.replace_scripts || !replacements.is_empty() && confirm_replacements(&replacements, console, out);
    let mut configured: Vec<String> = Vec::new();
    for (project, selection) in chosen {
        let name = targets::display(base, &project.root);
        let selection = InitSelection { replace_scripts: replace, ..selection.clone() };
        let mut approve = |finding: &Finding| approved || confirm_update(finding, console, out);
        match service.initialize(project, &selection, args.overwrite, &mut approve) {
            Ok(result) => emit(out, &result_text(&result)),
            Err(message) => {
                emit(err, ROLLBACK);
                let done = if configured.is_empty() { String::new() } else { format!(" Already configured: {}.", configured.join(", ")) };
                return fail(err, &format!("Could not initialize {name}: {message}{done}"));
            }
        }
        configured.push(name);
    }
    OK
}

/// Each project's own files relative to its root, then the files outside every project once,
/// relative to the repository root.
fn multi_plan_text(projects: &[&Project], plans: &[Vec<PlannedFileChange>], base: &Path) -> String {
    let mut text = String::from("Ward will make these changes:\n");
    for (project, plan) in projects.iter().zip(plans) {
        text.push_str(&format!("\nProject {}:\n", targets::display(base, &project.root)));
        plan.iter().filter(|change| change.action != FileAction::Unchanged && change.file.starts_with(&project.root)).for_each(|change| text.push_str(&file_line(&project.root, change)));
    }
    let mut shared: Vec<PlannedFileChange> = Vec::new();
    for change in plans.iter().flatten().filter(|change| !projects.iter().any(|project| change.file.starts_with(&project.root))) {
        match shared.iter_mut().find(|known| known.file == change.file) {
            Some(known) => merge(known, change),
            None => shared.push(change.clone()),
        }
    }
    shared.retain(|change| change.action != FileAction::Unchanged);
    if !shared.is_empty() {
        let repository = &projects[0].repository_root;
        text.push_str("\nRepository root:\n");
        shared.iter().for_each(|change| text.push_str(&file_line(repository, change)));
    }
    text.push('\n');
    text
}

/// One change for a file several plans touch: a conflict wins, then a creation, then any write.
fn merge(known: &mut PlannedFileChange, change: &PlannedFileChange) {
    let rank = |action: FileAction| match action {
        FileAction::Conflict => 3,
        FileAction::Create => 2,
        FileAction::Unchanged => 0,
        _ => 1,
    };
    if rank(change.action) > rank(known.action) {
        known.action = if rank(change.action) == 1 { FileAction::Modify } else { change.action };
    } else if rank(change.action) == 1 && rank(known.action) == 1 && change.action != known.action {
        known.action = FileAction::Modify;
    }
    for detail in &change.details {
        if !known.details.contains(detail) {
            known.details.push(detail.clone());
        }
    }
}

/// The selection the options give, or why they give none.
fn selection(args: &InitArgs, project: &Project, service: &InitService, interactive: bool, out: &mut dyn Write) -> Result<InitSelection, String> {
    let mut preset = args.preset.as_deref().map(Preset::parse).transpose()?;
    if preset.is_none() && args.gates.is_empty() {
        if !args.yes {
            return Err(no_selection(args, interactive, out));
        }
        preset = Some(Preset::Standard);
    }
    let gates = match preset {
        Some(chosen) => service.preset_gates(chosen, project, &args.gates)?,
        None => args.gates.clone(),
    };
    for gate in &gates {
        refuse_gate(gate)?;
        service.gate(project, gate)?;
    }
    if let Some(architecture) = &args.architecture {
        InitService::validate_architecture(architecture)?;
    }
    let integrations = if args.integrations.is_empty() { vec![NO_INTEGRATION.to_owned()] } else { args.integrations.clone() };
    Ok(InitSelection { preset, gates, integrations, architecture: args.architecture.clone().unwrap_or_else(|| DEFAULT_ARCHITECTURE.to_owned()), architecture_chosen: args.architecture.is_some(), quality_hooks: args.quality_hooks && args.shared_hooks.is_none(), ci: args.ci.clone(), agent_rules: args.agent_rules, prompt_hook: args.prompt_hook, replace_scripts: args.yes || args.replace_scripts })
}

/// Without a preset, a gate or `--yes`, 0.12.x starts the wizard, which ends at once without input.
fn no_selection(args: &InitArgs, interactive: bool, out: &mut dyn Write) -> String {
    if !args.integrations.is_empty() {
        return format!("No gate selection given. {NO_GATES}");
    }
    if interactive {
        return "The interactive setup wizard is not available in the Rust build yet; pass --preset, --gate or --yes.".to_owned();
    }
    emit(out, WIZARD_START);
    format!("Input ended before the gate selection. {NO_GATES}")
}

/// Asks whether a declared Maven plugin may move to the version the toolchain needs.
fn confirm_update(finding: &Finding, console: &dyn Console, out: &mut dyn Write) -> bool {
    let (current, selected) = (finding.current.as_deref().unwrap_or_default(), finding.selected.as_deref().unwrap_or_default());
    emit(out, &format!("Compatibility update proposed for {}: {current} -> {selected}\nReason: {}\nApply this Maven plugin update? [y/N]: ", finding.tool, finding.message));
    console.read_line().is_some_and(|answer| matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}

fn finish_hooks(outcome: Result<(), String>, err: &mut dyn Write) -> i32 {
    match outcome {
        Ok(()) => OK,
        Err(message) => fail(err, &message),
    }
}

/// Installs the quality hooks on their own, where Git runs them or in the shared folder. Every
/// project is planned first, so a conflict changes nothing; a failed install undoes the earlier ones.
fn run_hooks(service: &InitService, projects: &[&Project], args: &InitArgs, console: &dyn Console, out: &mut dyn Write) -> Result<(), String> {
    let mut placements = Vec::new();
    for project in projects {
        let placement = hook_placement(service, project, args, console, out)?;
        let plan = service.plan_quality_hooks(project, &placement);
        if let Some(conflict) = plan.iter().find(|change| change.action == FileAction::Conflict) {
            return Err(format!("{}. No files were changed.", conflict.details.join("; ")));
        }
        if args.dry_run {
            let shown: String = plan.iter().filter(|change| change.action != FileAction::Unchanged).map(|change| file_line(&project.root, change)).collect();
            emit(out, if shown.is_empty() { "No files would change.\n" } else { &shown });
        }
        placements.push(placement);
    }
    if !args.dry_run {
        let mut applied = Vec::new();
        for (project, placement) in projects.iter().zip(&placements) {
            match service.install_quality_hooks(project, placement) {
                Ok(change) => {
                    let files: String = change.result.changed.iter().map(|file| format!("  {file}\n")).collect();
                    emit(out, &format!("{}\n{files}", change.result.message));
                    applied.push(change);
                }
                Err(message) => {
                    applied.iter().rev().for_each(|change| service.rollback_quality_hooks(change));
                    return Err(message);
                }
            }
        }
    }
    if let Some(shared) = placements.iter().find(|placement| placement.shared_folder.is_some()) {
        emit(out, &format!("Teammates run once after cloning: {}\n", shared.teammate_command()));
    }
    Ok(())
}

fn hook_placement(service: &InitService, project: &Project, args: &InitArgs, console: &dyn Console, out: &mut dyn Write) -> Result<HookPlacement, String> {
    let Some(folder) = &args.shared_hooks else { return Ok(HookPlacement::default()) };
    let shared = HookPlacement::shared(folder, false)?;
    let set = !args.dry_run && set_hooks_path(shared.shared_folder.as_deref().unwrap_or_default(), service.hooks_path(project), args.yes, console, out);
    log::info!("event=shared-hooks hooks-path-set={set}");
    HookPlacement::shared(folder, set)
}

/// Never replaces a different `core.hooksPath` unasked; `--yes` only fills an unset one.
fn set_hooks_path(folder: &str, current: Option<String>, yes: bool, console: &dyn Console, out: &mut dyn Write) -> bool {
    let interactive = console.interactive() && !yes;
    let mut ask = |question: String| {
        emit(out, &question);
        console.read_line().is_some_and(|answer| matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
    };
    match current {
        Some(current) if current == folder => false,
        Some(current) => interactive && ask(format!("core.hooksPath points to {current}. Replace it with {folder}? [y/N]: ")),
        None => yes || interactive && ask(format!("Set core.hooksPath to {folder} for this clone? [y/N]: ")),
    }
}

/// Asks whether the member scripts that run another command may be replaced; only `y` agrees.
fn confirm_replacements(replacements: &[String], console: &dyn Console, out: &mut dyn Write) -> bool {
    let lines: String = replacements.iter().map(|line| format!("  {line}\n")).collect();
    emit(out, &format!("These member scripts already run a different command:\n{lines}Replace them? [y/n]: "));
    console.read_line().is_some_and(|answer| answer.trim() == "y")
}

fn refuse_gate(id: &str) -> Result<(), String> {
    match id {
        "api-compat" => Err("api-compat compares sources with the latest release tag, so it is offered only when a tag such as v1.2.3 is reachable from HEAD. Fetch tags or create one.".to_owned()),
        "crap" => Err(unported("--gate crap", "its configuration")),
        _ => Ok(()),
    }
}

fn unported(option: &str, what: &str) -> String {
    format!("ward init {option} is not available in the Rust build yet: it would write {what}. Use Ward 0.12.x for it.")
}

fn report_gates(service: &InitService, project: &Project, selection: &InitSelection, out: &mut dyn Write) {
    let Ok(gates) = service.selected_gates(project, selection) else { return };
    let text: String = gates
        .iter()
        .filter(|gate| selection.gates.contains(&gate.id))
        .map(|gate| if gate.available { format!("Selected quality gate '{}': AVAILABLE\n", gate.id) } else { format!("Selected quality gate '{}': UNAVAILABLE - {}\n", gate.id, gate.availability) })
        .collect();
    emit(out, &text);
}

/// What `--prompt-hook` does for the selected integrations, before the plan.
fn report_prompt_hook(selection: &InitSelection, out: &mut dyn Write) {
    if !selection.prompt_hook {
        return;
    }
    let agents: Vec<&String> = selection.integrations.iter().filter(|id| agent_ids().contains(&id.as_str())).collect();
    let unsupported: Vec<&&String> = agents.iter().filter(|id| !PROMPT_HOOK_IDS.contains(&id.as_str())).collect();
    let mut text = String::new();
    if unsupported.len() < agents.len() && !selection.gates.iter().any(|gate| gate == "secrets") {
        text.push_str("Prompt hook installed, but a project without a secrets gate scans no prompts: add a secrets check and [checks.secrets.prompts] to ward.toml.\n");
    }
    unsupported.iter().for_each(|id| text.push_str(&format!("Prompt hook is not supported for {id}: it has no hook event that can reject a prompt. None was installed.\n")));
    emit(out, &text);
}

/// One file of a plan, with its details below it.
fn file_line(root: &Path, change: &PlannedFileChange) -> String {
    let (verb, note) = match change.action {
        FileAction::Create => ("create", ""),
        FileAction::Modify => ("modify", ""),
        FileAction::Remove => ("remove", ""),
        FileAction::PreserveUserOwned => ("keep", "  (user-owned, not changed)"),
        FileAction::Conflict => ("conflict", "  (user-owned, blocks initialization)"),
        FileAction::Unchanged => ("unchanged", ""),
    };
    let details: String = change.details.iter().map(|detail| format!("{DETAIL_INDENT}{detail}\n")).collect();
    format!("  {verb:<10} {}{note}\n{details}", paths::relativize(root, &change.file).display())
}

fn plan_text(root: &Path, plan: &[PlannedFileChange]) -> String {
    let shown: Vec<&PlannedFileChange> = plan.iter().filter(|change| change.action != FileAction::Unchanged).collect();
    if shown.is_empty() {
        return "No files would change.\n".to_owned();
    }
    let mut text = String::from("Ward will make these changes:\n\n");
    for change in shown {
        text.push_str(&file_line(root, change));
    }
    text.push('\n');
    text
}

fn result_text(result: &InitResult) -> String {
    let mut text = format!("{} {}\n", if result.overwritten { "Updated" } else { "Created" }, result.file.display());
    if !result.tools.is_empty() {
        text.push_str(&format!("{}\n", result.tools_heading));
        result.tools.iter().for_each(|tool| text.push_str(&format!("- {tool}\n")));
    }
    result.preserved.iter().for_each(|file| text.push_str(&format!("Preserved user-owned rule file: {}\n", file.display())));
    result.warnings.iter().for_each(|warning| text.push_str(&format!("Warning: {warning}\n")));
    result.sections.iter().for_each(|file| text.push_str(&format!("Wrote Ward section: {}\n", file.display())));
    if result.integrations.is_empty() {
        text.push_str("No agent integration installed.\n");
    }
    for integration in &result.integrations {
        text.push_str(&format!("Integration: {}\n", integration.message));
        integration.changed.iter().for_each(|file| text.push_str(&format!("{file}\n")));
    }
    text
}

fn fail(err: &mut dyn Write, message: &str) -> i32 {
    emit(err, &format!("ward: {message}\n"));
    ERROR
}
