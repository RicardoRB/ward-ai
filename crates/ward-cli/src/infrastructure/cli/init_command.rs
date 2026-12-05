//! `ward init` without the wizard: resolves the selection from the options, prints the gates and,
//! with `--dry-run` or a conflict, the plan, then writes the files as 0.12.x does. This build
//! configures Python projects; other toolchains and the options that write other files say so.

use super::args::InitArgs;
use super::check_command::{Environment, Services};
use super::emit;
use super::integrate_command::directory;
use crate::application::init::service::{relative, InitResult, InitService, NO_INTEGRATION};
use crate::domain::agent::{agent_ids, FileAction, PlannedFileChange, PROMPT_HOOK_IDS};
use crate::application::agent::Console;
use crate::domain::init::compatibility::Finding;
use crate::domain::init::hooks::HookPlacement;
use crate::domain::init::{InitSelection, Preset};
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
    let start = directory(env, args.directory.as_deref());
    let not_found = || format!("No supported project detected in {}.", args.directory.as_deref().unwrap_or_else(|| Path::new(".")).display());
    let Some(mut project) = services.check.find_project(&start) else {
        return fail(err, &not_found());
    };
    project.xcode_scheme.clone_from(&args.scheme);
    let service = &services.init;
    if args.remove_quality_hooks {
        return match service.remove_quality_hooks(&project, args.dry_run) {
            Ok(result) => {
                let files: String = if args.dry_run { result.changed.iter().map(|file| format!("  {file}\n")).collect() } else { String::new() };
                emit(out, &format!("{}\n{files}", result.message));
                OK
            }
            Err(message) => fail(err, &message),
        };
    }
    if matches!(project.build_tool, BuildTool::Pdm | BuildTool::Hatch | BuildTool::Tuist | BuildTool::XcodeGen | BuildTool::Go) {
        return fail(err, &format!("Ward init supports Maven, Gradle, TypeScript, JavaScript, Python (uv, Poetry, pip), Rust (Cargo), Swift (SwiftPM, Xcode) and C# (.NET) projects; {} projects are not supported yet.", project.build_tool.display_name()));
    }
    if !service.supports(&project) {
        return fail(err, &format!("ward init in the Rust build configures Python, Maven, Gradle, Cargo, .NET, Swift and Node projects only so far; use Ward 0.12.x for this {} project.", project.build_tool.display_name()));
    }
    if !service.handles(&project) {
        return fail(err, &not_found());
    }
    let setup_given = args.preset.is_some() || !args.gates.is_empty() || !args.integrations.is_empty() || args.ci.is_some() || args.agent_rules || args.architecture.is_some();
    let hooks_asked = args.quality_hooks || args.shared_hooks.is_some();
    if hooks_asked && !setup_given && !args.overwrite && service.configuration_exists(&project) {
        return finish_hooks(run_hooks(service, &project, args, services.agents.console.as_ref(), out), err);
    }
    if service.configuration_exists(&project) && !args.overwrite {
        emit(out, "Kept existing ward.toml. No changes were made.\n");
        return OK;
    }
    let mut selection = match selection(args, &project, service, services.agents.console.interactive(), out) {
        Ok(selection) => selection,
        Err(message) => return fail(err, &message),
    };
    report_gates(service, &project, &selection, out);
    report_prompt_hook(&selection, out);
    let plan = match service.plan(&project, &selection, args.yes || args.accept_compatibility_updates) {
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
        return shared_hooks(service, &project, args, services.agents.console.as_ref(), out, err);
    }
    let console = &services.agents.console;
    if !selection.replace_scripts {
        match service.script_replacements(&project, &selection) {
            Ok(replacements) if !replacements.is_empty() => selection.replace_scripts = confirm_replacements(&replacements, console.as_ref(), out),
            Ok(_) => {}
            Err(message) => return fail(err, &message),
        }
    }
    let mut approve = |finding: &Finding| args.yes || args.accept_compatibility_updates || confirm_update(finding, console.as_ref(), out);
    let outcome = service.initialize(&project, &selection, args.overwrite, &mut approve);
    match outcome {
        Ok(result) => {
            emit(out, &result_text(&result));
            shared_hooks(service, &project, args, console.as_ref(), out, err)
        }
        Err(message) => {
            emit(err, ROLLBACK);
            fail(err, &message)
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
    if let Some(option) = args.unported {
        return Err(unported(option, "its files"));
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

/// After a run, installs the hooks in the shared folder `--shared-hooks` names.
fn shared_hooks(service: &InitService, project: &Project, args: &InitArgs, console: &dyn Console, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.shared_hooks.is_none() {
        return OK;
    }
    finish_hooks(run_hooks(service, project, args, console, out), err)
}

fn finish_hooks(outcome: Result<(), String>, err: &mut dyn Write) -> i32 {
    match outcome {
        Ok(()) => OK,
        Err(message) => fail(err, &message),
    }
}

/// Installs the quality hooks on their own, where Git runs them or in the shared folder; a
/// conflict changes nothing.
fn run_hooks(service: &InitService, project: &Project, args: &InitArgs, console: &dyn Console, out: &mut dyn Write) -> Result<(), String> {
    let placement = match &args.shared_hooks {
        None => HookPlacement::default(),
        Some(folder) => {
            let shared = HookPlacement::shared(folder, false)?;
            let set = !args.dry_run && set_hooks_path(shared.shared_folder.as_deref().unwrap_or_default(), service.hooks_path(project), args.yes, console, out);
            log::info!("event=shared-hooks hooks-path-set={set}");
            HookPlacement::shared(folder, set)?
        }
    };
    let plan = service.plan_quality_hooks(project, &placement);
    if let Some(conflict) = plan.iter().find(|change| change.action == FileAction::Conflict) {
        return Err(format!("{}. No files were changed.", conflict.details.join("; ")));
    }
    if args.dry_run {
        let shown: String = plan.iter().filter(|change| change.action != FileAction::Unchanged).map(|change| file_line(&project.root, change)).collect();
        emit(out, if shown.is_empty() { "No files would change.\n" } else { &shown });
    } else {
        let change = service.install_quality_hooks(project, &placement)?;
        let files: String = change.result.changed.iter().map(|file| format!("  {file}\n")).collect();
        emit(out, &format!("{}\n{files}", change.result.message));
    }
    if placement.shared_folder.is_some() {
        emit(out, &format!("Teammates run once after cloning: {}\n", placement.teammate_command()));
    }
    Ok(())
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
    format!("  {verb:<10} {}{note}\n{details}", relative(root, &change.file))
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
