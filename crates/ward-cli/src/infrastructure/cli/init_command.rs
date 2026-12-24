//! `ward init`: resolves the selection from the options or the setup wizard, prints the gates and,
//! with `--dry-run`, a conflict or a review, the plan, then writes the files as 0.12.x does.

use super::args::InitArgs;
use super::check_command::{Environment, Services};
use super::emit;
use super::init_wizard::{Wizard, NO_GATES};
use super::integrate_command::directory;
use crate::application::init::service::{relative, InitResult, InitService, NO_INTEGRATION};
use crate::application::init::targets::{self, Finder, Unresolved};
use crate::domain::agent::{agent_ids, FileAction, PlannedFileChange, PROMPT_HOOK_IDS};
use crate::application::agent::Console;
use crate::domain::init::compatibility::Finding;
use crate::domain::init::hooks::HookPlacement;
use crate::domain::init::descriptions::description;
use crate::domain::init::{InitSelection, Preset};
use crate::domain::paths;
use crate::domain::project::{BuildTool, DiscoveredProject, Project};
use crate::application::telemetry::Telemetry;
use crate::domain::telemetry::InitStep;
use std::io::Write;
use std::path::Path;

/// How strongly a planned action wins when several plans touch one file.
const RANK_CONFLICT: u8 = 3;
const RANK_CREATE: u8 = 2;
const RANK_WRITE: u8 = 1;
const RANK_UNCHANGED: u8 = 0;
const OK: i32 = 0;
const ERROR: i32 = 2;
const DEFAULT_ARCHITECTURE: &str = "layered";
const ROLLBACK: &str = "[WARNING] dev.ward.application.init.InitService: event=initialization-rollback status=applied\n";
const DETAIL_INDENT: &str = "               ";
const TELEMETRY_QUESTION: &str = "Help improve Ward? It would send usage metrics: its version, OS, languages, build tools, chosen gates, check durations, project size as a range, counts per Ward rule and crashes, under a random id.\nNever code, paths or names. `ward telemetry off` turns it off. Details: https://ricardorb.github.io/ward-ai/reference/telemetry/\nSend usage metrics? [y/N]: ";

/// How a run that did not fail ended.
enum Finished {
    /// The files of every chosen project are written.
    Written,
    /// Nothing to report: a preview, a refusal or only the hooks; with the exit code.
    Other(i32),
}

pub fn run(args: &InitArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut chosen = Vec::new();
    let outcome = configure(args, env, services, &mut chosen, (out, err));
    let failed_step = match outcome {
        Ok(Finished::Other(code)) => return code,
        Ok(Finished::Written) => None,
        Err(step) => Some(step),
    };
    if !args.dry_run {
        if failed_step.is_none() && !args.approval.yes {
            ask_telemetry(&services.telemetry, services.agents.console.as_ref(), out);
        }
        let projects: Vec<(&Project, &InitSelection)> = chosen.iter().map(|target| (&target.project, &target.selection)).collect();
        services.telemetry.init_finished(&projects, failed_step);
    }
    failed_step.map_or(OK, |_| ERROR)
}

/// Asks once, after the files are written; the end of the input is no answer.
fn ask_telemetry(telemetry: &Telemetry, console: &dyn Console, out: &mut dyn Write) {
    if !telemetry.should_ask() {
        return;
    }
    emit(out, TELEMETRY_QUESTION);
    let Some(answer) = console.read_line() else { return };
    if let Err(why) = telemetry.answer(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")) {
        emit(out, &format!("{why}\n"));
    }
}

/// Resolves the selection of every project into `chosen` and writes the files.
fn configure(args: &InitArgs, env: &Environment, services: &Services, chosen: &mut Vec<Target>, (out, err): (&mut dyn Write, &mut dyn Write)) -> Result<Finished, InitStep> {
    let base = directory(env, args.directory.as_deref());
    let service = &services.init;
    let console = services.agents.console.as_ref();
    let wizard = &mut Wizard::new(console, services.terminal.as_ref());
    let mut projects = match targets(args, &base, services, wizard, out) {
        Ok(projects) => projects,
        Err(message) => return Err(failed(err, InitStep::Detection, &message)),
    };
    projects.iter_mut().for_each(|project| project.xcode_scheme.clone_from(&args.scheme));
    if args.hooks.remove {
        return Ok(Finished::Other(remove_hooks(service, &projects, args.dry_run, out, err)));
    }
    if only_hooks_asked(args) && projects.iter().all(|project| service.configuration_exists(project)) {
        return Ok(Finished::Other(finish_hooks(run_hooks(service, &projects.iter().collect::<Vec<_>>(), args, console, out), err)));
    }
    choose(args, projects, service, wizard, chosen, (&mut *out, &mut *err))?;
    let Some(Target { selection, .. }) = chosen.first() else { return Ok(Finished::Other(OK)) };
    report_prompt_hook(selection, out);
    let finished = match chosen.as_slice() {
        [target] => run_one(target, args, service, wizard, out, err),
        _ => run_all(chosen, &base, args, service, wizard, out, err),
    }?;
    if args.shared_hooks.is_none() || matches!(finished, Finished::Other(code) if code != OK) || finish_hooks(run_hooks(service, &chosen_projects(chosen), args, console, out), err) == OK {
        return Ok(finished);
    }
    Err(InitStep::Write)
}

/// Asks for, or reads, the selection of each project that is to be written.
fn choose(args: &InitArgs, projects: Vec<Project>, service: &InitService, wizard: &mut Wizard, chosen: &mut Vec<Target>, (out, err): (&mut dyn Write, &mut dyn Write)) -> Result<(), InitStep> {
    let several = projects.len() > 1;
    for project in projects {
        if several {
            emit(out, &format!("Project {}:\n", project.root.display()));
        }
        let exists = service.configuration_exists(&project);
        if exists && !args.overwrite && (use_defaults(args, wizard) || !wizard.confirm(&format!("{} already exists. Overwrite it? [y/N]: ", project.root.join("ward.toml").display()), "overwrite", out)) {
            emit(out, "Kept existing ward.toml. No changes were made.\n");
            continue;
        }
        let earlier = chosen.iter().find(|known| known.project.build_tool.toolchain() == project.build_tool.toolchain()).map(|known| known.selection.clone());
        let previous = if exists && earlier.is_none() { service.previous_gates(&project) } else { Vec::new() };
        let selection = match earlier.map_or_else(|| selection(args, &project, service, wizard, &previous, out), Ok) {
            Ok(selection) => selection,
            Err(message) => return Err(failed(err, InitStep::Selection, &message)),
        };
        if let Err(message) = report_gates(service, &project, &selection, out) {
            return Err(failed(err, InitStep::Selection, &message));
        }
        chosen.push(Target { project, selection, overwrite: args.overwrite || exists });
    }
    Ok(())
}

fn failed(err: &mut dyn Write, step: InitStep, message: &str) -> InitStep {
    fail(err, message);
    step
}

/// True when the options ask for Git hooks and for nothing else to set up.
fn only_hooks_asked(args: &InitArgs) -> bool {
    let setup_given = args.preset.is_some() || !args.gates.is_empty() || !args.integrations.is_empty() || args.ci.is_some() || args.agent_files.rules || args.architecture.is_some();
    (args.hooks.install || args.shared_hooks.is_some()) && !setup_given && !args.overwrite
}

/// The projects to configure, or why there are none.
fn targets(args: &InitArgs, base: &Path, services: &Services, wizard: &Wizard, out: &mut dyn Write) -> Result<Vec<Project>, String> {
    let service = &services.init;
    let not_found = || format!("No supported project detected in {}.", base.display());
    let supported = |project: &Project| unsupported(service, project).is_none() && service.handles(project);
    let detect = |dir: &Path| services.check.find_project(dir);
    let discover = |dir: &Path| service.discover(dir);
    let members = |project: &Project| service.own_language_members(project);
    let finder = Finder { detect: &detect, discover: &discover, supported: &supported, members: &members };
    let found = match targets::resolve(&finder, base, &args.projects) {
        Ok(found) => found,
        Err(Unresolved::Message(message)) => return Err(message),
        Err(Unresolved::NotFound { containing }) => return Err(containing.filter(|project| project.build_tool != BuildTool::None).and_then(|project| unsupported(service, &project)).unwrap_or_else(not_found)),
    };
    let ids: Vec<String> = found.projects.iter().map(|candidate| targets::display(base, &candidate.project.root)).collect();
    if found.choice_required && wizard.terminal() && !args.approval.yes {
        let labels: Vec<String> = found.projects.iter().zip(&ids).map(|(candidate, id)| project_label(id, candidate)).collect();
        let chosen = wizard.projects(&labels, &ids, out)?;
        return Ok(found.projects.into_iter().zip(ids).filter(|(_, id)| chosen.contains(id)).map(|(candidate, _)| candidate.project).collect());
    }
    if found.choice_required {
        let options: Vec<String> = ids.iter().map(|id| format!("--project {id}")).collect();
        return Err(format!("Found several projects. Choose them with --project: {}. No files were changed.", options.join(" ")));
    }
    if let Some(containing) = found.projects.first().filter(|first| !found.discovered && args.projects.is_empty() && first.project.root != base) {
        emit(out, &format!("Configuring the project in {}, which contains this folder.\n", containing.project.root.display()));
    }
    if found.discovered {
        emit(out, &format!("Discovered project {}.\n", ids[0]));
    }
    Ok(found.projects.into_iter().map(|candidate| candidate.project).collect())
}

/// A discovered project as the wizard lists it: its folder, build tool and module count.
fn project_label(id: &str, candidate: &DiscoveredProject) -> String {
    let modules = match candidate.module_count {
        0 => String::new(),
        1 => ", 1 module".to_owned(),
        count => format!(", {count} modules"),
    };
    format!("{id} ({}{modules})", candidate.project.build_tool.display_name())
}

/// Why init does not configure the project's toolchain, if it does not.
fn unsupported(service: &InitService, project: &Project) -> Option<String> {
    if matches!(project.build_tool, BuildTool::Pdm | BuildTool::Hatch | BuildTool::Tuist | BuildTool::XcodeGen | BuildTool::Go) {
        return Some(format!("Ward init supports Maven, Gradle, TypeScript, JavaScript, Python (uv, Poetry, pip), Rust (Cargo), Swift (SwiftPM, Xcode) and C# (.NET) projects; {} projects are not supported yet.", project.build_tool.display_name()));
    }
    (!service.supports(project)).then(|| format!("ward init in the Rust build configures Python, Maven, Gradle, Cargo, .NET, Swift and Node projects only so far; use Ward 0.12.x for this {} project.", project.build_tool.display_name()))
}

/// One project to configure, with its answers and whether its ward.toml is replaced.
struct Target {
    project: Project,
    selection: InitSelection,
    overwrite: bool,
}

fn chosen_projects(chosen: &[Target]) -> Vec<&Project> {
    chosen.iter().map(|target| &target.project).collect()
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
fn run_one(target: &Target, args: &InitArgs, service: &InitService, wizard: &Wizard, out: &mut dyn Write, err: &mut dyn Write) -> Result<Finished, InitStep> {
    let (project, mut selection, console) = (&target.project, target.selection.clone(), wizard.console());
    let plan = match service.plan(project, &selection, args.approval.yes || args.approval.accept_compatibility_updates) {
        Ok(plan) => plan,
        Err(message) => return Err(failed(err, InitStep::Plan, &message)),
    };
    let conflicts: Vec<&PlannedFileChange> = plan.iter().filter(|change| change.action == FileAction::Conflict).collect();
    if args.dry_run || !conflicts.is_empty() {
        emit(out, &plan_text(&project.root, &plan));
    }
    if !conflicts.is_empty() && !args.dry_run {
        let reasons: Vec<String> = conflicts.iter().map(|change| if change.details.is_empty() { relative(&project.root, &change.file) } else { change.details.join("; ") }).collect();
        return Err(failed(err, InitStep::Conflict, &format!("Cannot initialize {}: the selected changes conflict with user-owned content ({}). No files were changed.", project.root.display(), reasons.join(", "))));
    }
    if args.dry_run {
        return Ok(Finished::Other(OK));
    }
    if !selection.replace_scripts {
        match service.script_replacements(project, &selection) {
            Ok(replacements) if !replacements.is_empty() => selection.replace_scripts = confirm_replacements(&replacements, console, out),
            Ok(_) => {}
            Err(message) => return Err(failed(err, InitStep::Plan, &message)),
        }
    }
    if reviews(args, wizard) {
        emit(out, &plan_text(&project.root, &plan));
        match wizard.review(out) {
            Ok(true) => {}
            Ok(false) => {
                emit(out, "No changes made.\n");
                return Ok(Finished::Other(OK));
            }
            Err(message) => return Err(failed(err, InitStep::Write, &message)),
        }
    }
    let mut approve = |finding: &Finding| args.approval.yes || args.approval.accept_compatibility_updates || confirm_update(finding, console, out);
    match service.initialize(project, &selection, target.overwrite, &mut approve) {
        Ok(result) => {
            emit(out, &result_text(&result));
            Ok(Finished::Written)
        }
        Err(message) => {
            emit(err, ROLLBACK);
            Err(failed(err, InitStep::Write, &message))
        }
    }
}

/// Plans every project, prints one grouped plan for `--dry-run` or a conflict, asks once about
/// member scripts, then configures the projects in order; a failure names those already done.
fn run_all(chosen: &[Target], base: &Path, args: &InitArgs, service: &InitService, wizard: &Wizard, out: &mut dyn Write, err: &mut dyn Write) -> Result<Finished, InitStep> {
    let (console, review) = (wizard.console(), reviews(args, wizard));
    let approved = args.approval.yes || args.approval.accept_compatibility_updates;
    let plans = match plan_all(chosen, service, approved) {
        Ok(plans) => plans,
        Err(message) => return Err(failed(err, InitStep::Plan, &message)),
    };
    if let Some(end) = preview(chosen, &plans, base, (args.dry_run, review), out, err) {
        return end;
    }
    let replacements = match all_replacements(chosen, service) {
        Ok(replacements) => replacements,
        Err(message) => return Err(failed(err, InitStep::Plan, &message)),
    };
    let replace = args.approval.yes || args.approval.replace_scripts || !replacements.is_empty() && confirm_replacements(&replacements, console, out);
    if let Some(end) = review_exit(review.then(|| wizard.review(out)), out, err) {
        return end;
    }
    initialize_all(chosen, base, replace, approved, (service, console), out, err)
}

/// Prints the plan for `--dry-run`, a conflict or a review; how the run ends when that ends it.
fn preview(chosen: &[Target], plans: &[Vec<PlannedFileChange>], base: &Path, (dry_run, review): (bool, bool), out: &mut dyn Write, err: &mut dyn Write) -> Option<Result<Finished, InitStep>> {
    let conflict = plans.iter().flatten().any(|change| change.action == FileAction::Conflict);
    if dry_run || conflict || review {
        emit(out, &multi_plan_text(&chosen_projects(chosen), plans, base));
    }
    if dry_run {
        return Some(Ok(Finished::Other(OK)));
    }
    conflict.then(|| Err(failed(err, InitStep::Conflict, "Cannot initialize: the selected changes conflict with user-owned content. No files were changed.")))
}

/// How the run ends when the review ends it: declined, or failed.
fn review_exit(review: Option<Result<bool, String>>, out: &mut dyn Write, err: &mut dyn Write) -> Option<Result<Finished, InitStep>> {
    match review {
        Some(Ok(false)) => {
            emit(out, "No changes made.\n");
            Some(Ok(Finished::Other(OK)))
        }
        Some(Err(message)) => Some(Err(failed(err, InitStep::Selection, &message))),
        _ => None,
    }
}

fn plan_all(chosen: &[Target], service: &InitService, approved: bool) -> Result<Vec<Vec<PlannedFileChange>>, String> {
    chosen.iter().map(|target| service.plan(&target.project, &target.selection, approved)).collect()
}

fn all_replacements(chosen: &[Target], service: &InitService) -> Result<Vec<String>, String> {
    let mut replacements = Vec::new();
    for Target { project, selection, .. } in chosen {
        replacements.extend(service.script_replacements(project, selection)?);
    }
    Ok(replacements)
}

/// Configures the projects in order; a failure names those already done.
fn initialize_all(chosen: &[Target], base: &Path, replace: bool, approved: bool, (service, console): (&InitService, &dyn Console), out: &mut dyn Write, err: &mut dyn Write) -> Result<Finished, InitStep> {
    let mut configured: Vec<String> = Vec::new();
    for Target { project, selection, overwrite } in chosen {
        let name = targets::display(base, &project.root);
        let selection = InitSelection { replace_scripts: replace, ..selection.clone() };
        let mut approve = |finding: &Finding| approved || confirm_update(finding, console, out);
        match service.initialize(project, &selection, *overwrite, &mut approve) {
            Ok(result) => emit(out, &result_text(&result)),
            Err(message) => {
                emit(err, ROLLBACK);
                let done = if configured.is_empty() { String::new() } else { format!(" Already configured: {}.", configured.join(", ")) };
                return Err(failed(err, InitStep::Write, &format!("Could not initialize {name}: {message}{done}")));
            }
        }
        configured.push(name);
    }
    Ok(Finished::Written)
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
        FileAction::Conflict => RANK_CONFLICT,
        FileAction::Create => RANK_CREATE,
        FileAction::Unchanged => RANK_UNCHANGED,
        _ => RANK_WRITE,
    };
    if rank(change.action) > rank(known.action) {
        known.action = if rank(change.action) == RANK_WRITE { FileAction::Modify } else { change.action };
    } else if rank(change.action) == RANK_WRITE && rank(known.action) == RANK_WRITE && change.action != known.action {
        known.action = FileAction::Modify;
    }
    for detail in &change.details {
        if !known.details.contains(detail) {
            known.details.push(detail.clone());
        }
    }
}

/// Whether a terminal run without `--yes` shows the plan and asks before writing.
fn reviews(args: &InitArgs, wizard: &Wizard) -> bool {
    wizard.terminal() && !args.approval.yes
}

/// Whether unanswered questions take their defaults: with `--yes`, or when input that is not a
/// terminal comes with a preset, a gate or an integration.
fn use_defaults(args: &InitArgs, wizard: &Wizard) -> bool {
    args.approval.yes || !wizard.terminal() && (args.preset.is_some() || !args.gates.is_empty() || !args.integrations.is_empty())
}

/// The selection the options give, with the wizard asking for what they leave out.
fn selection(args: &InitArgs, project: &Project, service: &InitService, wizard: &mut Wizard, previous: &[String], out: &mut dyn Write) -> Result<InitSelection, String> {
    let defaults = use_defaults(args, wizard);
    let gates_given = args.preset.is_some() || !args.gates.is_empty();
    let hooks_given = args.hooks.install || args.shared_hooks.is_some();
    if !defaults {
        wizard.add_questions(usize::from(!gates_given) * 2 + usize::from(args.integrations.is_empty()) + usize::from(!hooks_given));
    }
    let preset = choose_preset(args, defaults, gates_given, wizard, out)?;
    let integrations = choose_integrations(args, defaults, wizard, out)?;
    let gates = choose_gates(args, (preset, gates_given), (project, service), previous, wizard, out)?;
    let (architecture, architecture_chosen) = choose_architecture(args, preset, defaults || gates_given, wizard, out)?;
    InitService::validate_architecture(&architecture)?;
    let quality_hooks = choose_hooks(args, hooks_given || defaults, wizard, out);
    Ok(InitSelection { preset, gates, integrations, architecture, architecture_chosen, quality_hooks, ci: args.ci.clone(), agent_files: args.agent_files, replace_scripts: args.approval.yes || args.approval.replace_scripts })
}

fn choose_preset(args: &InitArgs, defaults: bool, gates_given: bool, wizard: &mut Wizard, out: &mut dyn Write) -> Result<Option<Preset>, String> {
    if gates_given {
        args.preset.as_deref().map(Preset::parse).transpose()
    } else if args.approval.yes {
        Ok(Some(Preset::Standard))
    } else if defaults {
        Err(format!("No gate selection given. {NO_GATES}"))
    } else {
        wizard.step(out);
        wizard.preset(out)
    }
}

fn choose_integrations(args: &InitArgs, defaults: bool, wizard: &mut Wizard, out: &mut dyn Write) -> Result<Vec<String>, String> {
    if !args.integrations.is_empty() {
        Ok(args.integrations.clone())
    } else if defaults {
        Ok(vec![NO_INTEGRATION.to_owned()])
    } else {
        wizard.step(out);
        wizard.integrations(out)
    }
}

/// The gates the options name, those of the preset, or the ones the wizard asks for.
fn choose_gates(args: &InitArgs, (preset, gates_given): (Option<Preset>, bool), (project, service): (&Project, &InitService), previous: &[String], wizard: &mut Wizard, out: &mut dyn Write) -> Result<Vec<String>, String> {
    match preset {
        Some(chosen) if gates_given || args.approval.yes => service.preset_gates(chosen, project, &args.gates),
        None if gates_given => Ok(args.gates.clone()),
        _ => {
            wizard.step(out);
            let preselected = match preset {
                Some(chosen) => service.preset_gates(chosen, project, &[])?,
                None => previous.to_vec(),
            };
            wizard_gates(project, service, &preselected, wizard, out)
        }
    }
}

/// The architecture style, and whether the user chose it.
fn choose_architecture(args: &InitArgs, preset: Option<Preset>, unasked: bool, wizard: &mut Wizard, out: &mut dyn Write) -> Result<(String, bool), String> {
    match &args.architecture {
        Some(architecture) => Ok((architecture.clone(), true)),
        None if unasked || preset != Some(Preset::Strict) => Ok((DEFAULT_ARCHITECTURE.to_owned(), false)),
        None => {
            wizard.add_questions(1);
            wizard.step(out);
            Ok((wizard.architecture(DEFAULT_ARCHITECTURE, out)?, true))
        }
    }
}

fn choose_hooks(args: &InitArgs, decided: bool, wizard: &mut Wizard, out: &mut dyn Write) -> bool {
    if decided {
        args.hooks.install && args.shared_hooks.is_none()
    } else {
        wizard.step(out);
        wizard.confirm("Install Ward pre-commit and pre-push quality hooks? [y/N]: ", "quality-hooks", out)
    }
}

/// Asks for the gates, listing those the project's JDK cannot run apart.
fn wizard_gates(project: &Project, service: &InitService, preselected: &[String], wizard: &Wizard, out: &mut dyn Write) -> Result<Vec<String>, String> {
    let (offered, omitted) = service.wizard_gates(project)?;
    omitted.iter().for_each(|note| emit(out, &format!("Unavailable on this JDK: {note}\n")));
    let toolchain = project.build_tool.toolchain();
    let choices: Vec<(String, String)> = offered.iter().map(|gate| (gate.id.clone(), format!("{} - {}{}", gate.id, description(toolchain, &gate.id), if gate.available { "" } else { " [unavailable]" }))).collect();
    wizard.gates(&choices, preselected, out)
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
    let set = !args.dry_run && set_hooks_path(shared.shared_folder.as_deref().unwrap_or_default(), service.hooks_path(project), args.approval.yes, console, out);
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
        _ => Ok(()),
    }
}

/// Prints each selected gate in the order chosen, stopping at the first that cannot be selected.
fn report_gates(service: &InitService, project: &Project, selection: &InitSelection, out: &mut dyn Write) -> Result<(), String> {
    for id in &selection.gates {
        refuse_gate(id)?;
        let gate = service.chosen_gate(project, selection, id)?;
        emit(out, &if gate.available { format!("Selected quality gate '{}': AVAILABLE\n", gate.id) } else { format!("Selected quality gate '{}': UNAVAILABLE - {}\n", gate.id, gate.availability) });
    }
    service.selected_gates(project, selection).map(|_| ())
}

/// What `--prompt-hook` does for the selected integrations, before the plan.
fn report_prompt_hook(selection: &InitSelection, out: &mut dyn Write) {
    if !selection.agent_files.prompt_hook {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::telemetry::{Host, Senders};
    use crate::domain::telemetry::{Consent, ConsentStore, Event, EventSink};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone)]
    struct Stored(Rc<RefCell<Consent>>);

    impl ConsentStore for Stored {
        fn read(&self) -> Consent {
            self.0.borrow().clone()
        }
        fn write(&self, consent: &Consent) -> Result<(), String> {
            *self.0.borrow_mut() = consent.clone();
            Ok(())
        }
    }

    struct Nowhere;

    impl EventSink for Nowhere {
        fn send(&self, _: &Event) {}
    }

    struct Typed(Option<&'static str>);

    impl Console for Typed {
        fn read_line(&self) -> Option<String> {
            self.0.map(str::to_owned)
        }
        fn read_payload(&self, _: usize) -> Vec<u8> {
            Vec::new()
        }
        fn interactive(&self) -> bool {
            true
        }
    }

    /// Asks with `typed` as the input and returns what was printed and what is stored.
    fn asked(typed: Option<&'static str>, service: bool) -> (String, Consent) {
        let stored = Stored(Rc::new(RefCell::new(Consent::Unanswered)));
        let telemetry = Telemetry {
            store: Some(Box::new(stored.clone())),
            senders: service.then(|| Senders { detached: Box::new(Nowhere), direct: Box::new(Nowhere) }),
            host: Host { interactive: true, ..Host::default() },
            known_rules: Default::default(),
            new_id: Box::new(|| "an-id".to_owned()),
        };
        let mut out = Vec::new();
        ask_telemetry(&telemetry, &Typed(typed), &mut out);
        (String::from_utf8(out).unwrap(), stored.read())
    }

    #[test]
    fn the_question_defaults_to_no_and_only_a_yes_creates_an_id() {
        assert_eq!(asked(Some("y"), true).1, Consent::Granted("an-id".to_owned()));
        assert_eq!(asked(Some(""), true).1, Consent::Declined);
        assert_eq!(asked(Some("nope"), true).1, Consent::Declined);
    }

    #[test]
    fn the_end_of_the_input_is_no_answer_and_a_build_without_a_service_does_not_ask() {
        let (out, consent) = asked(None, true);
        assert!(out.ends_with("[y/N]: ") && out.contains("reference/telemetry/") && out.contains("Never code, paths or names"), "{out}");
        assert_eq!(consent, Consent::Unanswered);
        assert_eq!(asked(Some("y"), false), (String::new(), Consent::Unanswered));
    }
}
