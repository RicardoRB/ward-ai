//! Wires the object graph of the process, explicitly: Rust has no runtime container and the
//! 0.12.x Dagger component is explicit too.

use super::analysis::{ApiCompatNativeGates, CoreNativeGates, CoverageNativeGates, DependencyNativeGates, EngineNativeGates, FileAnalysisCaches, FileRuleSelection, FileSystemManifests, FileSystemRuleConfigurations, FileSystemSourceUnits, RuleFileFormatExclusions, Locations, NativeDocuments, NativePromptScans, NativeVulnerabilityDatabases, UnavailableNativeGates, RecordedWork, RunTimings, WatchedFiles, bundled_catalog, bundled_toolkit};
use super::cli::{self, AgentServices, DoctorServices, Environment, Services};
use super::config::TomlConfigurationReader;
use super::openapi::{GitRevisionFiles, OpenApiNativeGates};
use crate::application::openapi::OpenApiPreflight;
use super::hotspots::{GitChangeHistory, SourceComplexity};
use super::format::{EditorConfigFormatTargets, FileSystemSourceFiles};
use super::process::{GitWorkingTree, ProcessAgentRunners, ProcessCommandExecutor};
use super::project::{FilePathExistence, FileSystemProjectDiscovery, FileSystemProjectInspection};
use super::report::FileReportSink;
use super::telemetry::{random_id, DetachedEventSink, FileConsentStore, ServiceEventSink};
use crate::application::telemetry::{Host, Senders, Telemetry};
use crate::domain::telemetry::{ConsentStore, EventSink};
use std::panic::AssertUnwindSafe;
use crate::application::analysis::{ProjectManifests, ProjectReads, RuleConfigurationFiles, SourceUnits};
use crate::application::check_service::CheckService;
use crate::application::format::FormatService;
use crate::application::hotspots::HotspotsService;
use crate::application::run_mode::RunMode;
use crate::application::gates::GateFactory;
use crate::application::quality_loop::QualityLoop;
use crate::application::prompt_guard::PromptGuard;
use crate::application::rules::RulesService;
use crate::application::agent::{AgentIntegration, HookScope, IntegrationService};
use crate::application::init::prompt_hook::PromptHookConfiguration;
use crate::application::learning::LearningService;
use crate::domain::process::CommandExecutor;
use crate::domain::project::ProjectInspection;
use super::agent::integrations;
use super::init::{toolchain_setups, BuildFilePins, FileConfigurationStorage, GitInitEnvironment, GitQualityHooks, OwnedSectionWriter};
use crate::application::init::service::InitService;
use super::learning::{system_instant, JsonLearningStore};
use super::process::{GitProjectChanges, PosixRawTerminal, ProcessConsole};
use super::doctor::{FileUpdateCheckCache, GithubReleaseLookup, ProcessRuntimeJdk, ProcessXcodeInspection, SystemEnvironmentInspection};
use crate::application::doctor::{DoctorService, ToolchainPorts, UpdateCheck, UpdateHost, UpdateNotice, OPT_OUT};
use super::installation::FileSystemInstallationInspection;
use std::io::IsTerminal;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::port::{FileWork, WorkLimit};
use ward_analysis_engine::domain::format::{FormatterEntry, FormatterRegistry};
use ward_frontend::infrastructure::format::csharp::{CSharpFormatSyntax, CSharpFormatter};
use ward_frontend::infrastructure::format::java::{JavaFormatSyntax, JavaFormatter};
use ward_frontend::infrastructure::format::kotlin::{KotlinFormatSyntax, KotlinFormatter};
use ward_frontend_node::infrastructure::format::ecma::{JavaScriptFormatSyntax, JavaScriptFormatter, TypeScriptFormatSyntax, TypeScriptFormatter};
use ward_frontend::infrastructure::format::python::{PythonFormatSyntax, PythonFormatter};
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};
use ward_frontend::infrastructure::format::rust::{RustFormatSyntax, RustFormatter};

/// Runs `ward` with the arguments, directory and streams of this process; returns its exit code.
pub fn run_process() -> i32 {
    let args: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    let environment = Environment {
        directory: std::env::current_dir().unwrap_or_default(),
        jobs: std::env::var("WARD_JOBS").ok(),
    };
    let executor = Rc::new(ProcessCommandExecutor);
    let registry = FormatterRegistry::new()
        .with(FormatterEntry { formatter: Box::new(JavaFormatter), syntax: Box::new(JavaFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(KotlinFormatter), syntax: Box::new(KotlinFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(PythonFormatter), syntax: Box::new(PythonFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(RustFormatter), syntax: Box::new(RustFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(SwiftFormatter), syntax: Box::new(SwiftFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(CSharpFormatter), syntax: Box::new(CSharpFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(TypeScriptFormatter), syntax: Box::new(TypeScriptFormatSyntax) })
        .with(FormatterEntry { formatter: Box::new(JavaScriptFormatter), syntax: Box::new(JavaScriptFormatSyntax) });
    let format = Rc::new(FormatService::new(
        registry,
        Box::new(EditorConfigFormatTargets::new(executor.clone())),
        Box::new(RuleFileFormatExclusions::new(Box::new(TomlConfigurationReader))),
        Box::new(FileSystemSourceFiles),
        Box::new(FileSystemSourceFiles),
    ));
    let sources: Rc<dyn SourceUnits> = Rc::new(FileSystemSourceUnits::new(executor.clone()));
    let manifests: Rc<dyn ProjectManifests> = Rc::new(FileSystemManifests::new(executor.clone()));
    let configurations: Rc<dyn RuleConfigurationFiles> = Rc::new(FileSystemRuleConfigurations);
    let mode = Rc::new(RunMode::default());
    let locations = Locations { home: std::env::var_os("HOME").map(Into::into).unwrap_or_default(), gradle_home: std::env::var("GRADLE_USER_HOME").ok() };
    let documents = NativeDocuments::new(locations.clone(), env!("CARGO_PKG_VERSION"));
    let dependencies = DependencyNativeGates::new(Rc::clone(&configurations), Rc::clone(&mode), Rc::new(FileSystemProjectDiscovery), locations, env!("CARGO_PKG_VERSION"), Box::new(UnavailableNativeGates));
    let hotspots = HotspotsService::new(Box::new(GitChangeHistory::new(executor.clone())), Box::new(SourceComplexity::new(Rc::clone(&sources))));
    let catalog = bundled_catalog().0;
    let telemetry = telemetry(catalog.iter().map(|rule| rule.id().to_owned()).collect());
    let rules = RulesService::new(catalog, Rc::clone(&configurations), Box::new(FileRuleSelection));
    let watched: Arc<dyn FileWork> = Arc::new(WatchedFiles::new(std::io::stderr().is_terminal()));
    let timings = run_timings(&args, &environment, &watched);
    let timing: Arc<dyn FileWork> = timings.as_ref().map_or_else(|| Arc::clone(&watched), |(work, _)| Arc::clone(work) as Arc<dyn FileWork>);
    let mut toolkit = bundled_toolkit();
    toolkit.engine = toolkit
        .engine
        .with_work_limit(Arc::new(work_limit(&args, &environment)))
        .with_file_work(Arc::clone(&timing));
    toolkit.caches = Box::new(FileAnalysisCaches::new(std::env::var("WARD_CACHE_DIR").ok()));
    let toolkit = Rc::new(toolkit);
    let configuration_files = toolkit.configuration_files();
    let core = CoreNativeGates::new(executor.clone(), Rc::clone(&configurations), Box::new(dependencies));
    let api_compat = ApiCompatNativeGates::new(Box::new(core));
    let behind = CoverageNativeGates::new(executor.clone(), Rc::clone(&sources), Box::new(api_compat));
    let openapi = OpenApiNativeGates::new(Rc::clone(&toolkit), Rc::clone(&configurations), executor.clone(), Box::new(behind));
    let native = EngineNativeGates::new(toolkit, ProjectReads { sources: Rc::clone(&sources), manifests, configurations: Rc::clone(&configurations) }, Rc::clone(&format), Box::new(openapi));
    let factory = GateFactory::new(executor.clone(), Box::new(native));
    let check = CheckService::new(
        Box::new(FileSystemProjectInspection),
        Box::new(TomlConfigurationReader),
        factory,
        Box::new(FilePathExistence),
    )
    .with_run_mode(mode)
    .with_configuration_files(configuration_files)
    .with_members(Rc::new(FileSystemProjectDiscovery))
    .with_preflight(Box::new(OpenApiPreflight::new(Rc::new(GitRevisionFiles::new(executor.clone())))));
    let quality_loop = QualityLoop::new(Box::new(ProcessAgentRunners), Box::new(GitWorkingTree::new(executor.clone())));
    let prompts = PromptGuard::new(Box::new(FileSystemProjectInspection), Box::new(TomlConfigurationReader), Box::new(FilePathExistence), Box::new(NativePromptScans::new(executor.clone(), Rc::clone(&configurations))));
    let agents = agent_services(&executor);
    let doctor = doctor_services(&executor);
    let init = init_service(&executor);
    let services = Services { agents, doctor, init, terminal: Box::new(PosixRawTerminal), check, prompts, documents: Box::new(documents), vulnerabilities: Box::new(NativeVulnerabilityDatabases::new(env!("CARGO_PKG_VERSION"))), quality_loop, rules, hotspots, format, sink: Box::new(FileReportSink), version: env!("CARGO_PKG_VERSION").to_owned(), timing, telemetry };
    cli::logging::install();
    // Unlocked streams: a worker thread that logs would wait forever on a lock held for the whole run.
    let code = reporting_crashes(&args, &services.telemetry, || cli::run(&args, &environment, &services, &mut std::io::stdout(), &mut std::io::stderr()));
    timings.map_or(code, |(_, timings)| timings.finish(code, &mut std::io::stderr()))
}

/// Runs `run`; a panic is reported by its command name alone and then goes on as before.
fn reporting_crashes(args: &[String], telemetry: &Telemetry, run: impl FnOnce() -> i32) -> i32 {
    std::panic::catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|panic| {
        command_of(args).into_iter().for_each(|command| telemetry.crashed(command));
        std::panic::resume_unwind(panic)
    })
}

/// The command of the arguments as Ward names it, never one of their values; none for telemetry
/// itself, which reports nothing about itself.
fn command_of(args: &[String]) -> Option<&'static str> {
    let word = args.iter().find(|arg| !arg.starts_with('-'))?;
    cli::COMMANDS.into_iter().find(|command| word == command).filter(|command| *command != "telemetry")
}

/// The use case of the usage metrics. A release is built with the address its events go to;
/// nothing at run time can change it, so no setting can send the events elsewhere.
fn telemetry(known_rules: std::collections::BTreeSet<String>) -> Telemetry {
    let variable = |name: &str| std::env::var(name).ok();
    let set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let store = FileConsentStore::for_user(variable("XDG_CONFIG_HOME"), variable("HOME"), variable("USERPROFILE"));
    let service = ServiceEventSink::new(option_env!("WARD_TELEMETRY_URL"));
    let senders = service.map(|direct| Senders {
        detached: Box::new(DetachedEventSink::new(std::env::current_exe().ok(), &["telemetry", "send"])),
        direct: Box::new(direct) as Box<dyn EventSink>,
    });
    let host = Host {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        ci: set("CI"),
        do_not_track: set("DO_NOT_TRACK") && variable("DO_NOT_TRACK").as_deref() != Some("0"),
        interactive: std::io::stdin().is_terminal() && std::io::stdout().is_terminal(),
    };
    Telemetry { store: store.map(|store| Box::new(store) as Box<dyn ConsentStore>), senders, host, known_rules, new_id: Box::new(random_id) }
}

/// The recorder of `ward check --timings` and `--trace-file`, in front of `watched`; none without
/// either option, so a plain run pays nothing for them.
fn run_timings(args: &[String], environment: &Environment, watched: &Arc<dyn FileWork>) -> Option<(Arc<RecordedWork>, RunTimings)> {
    let cli::Action::Check(check) = cli::parse(args, environment.jobs.as_deref()).action else { return None };
    if !check.detail.timings && check.trace_file.is_none() {
        return None;
    }
    let work = Arc::new(RecordedWork::new(Arc::clone(watched)));
    Some((Arc::clone(&work), RunTimings::new(work, check.detail.timings, check.trace_file)))
}

/// The threads of `--jobs` (or `$WARD_JOBS`) for `ward check`, all cores for `auto`, its default;
/// one for every other command.
fn work_limit(args: &[String], environment: &Environment) -> WorkLimit {
    let jobs = match cli::parse(args, environment.jobs.as_deref()).action {
        cli::Action::Check(check) => check.jobs,
        _ => 1,
    };
    let threads = if jobs == 0 { std::thread::available_parallelism().map_or(1, NonZeroUsize::get) } else { jobs };
    WorkLimit::new(threads).unwrap_or_else(WorkLimit::serial)
}

/// The use case of `ward init`.
fn init_service(executor: &Rc<ProcessCommandExecutor>) -> InitService {
    let shared: Rc<dyn CommandExecutor> = executor.clone();
    let setups = toolchain_setups(&shared);
    InitService::new(setups, Box::new(GitInitEnvironment::new(executor.clone())), Box::new(FileConfigurationStorage), Box::new(OwnedSectionWriter), Rc::from(integrations()), Box::new(GitQualityHooks::new(executor.clone())), Rc::new(FileSystemProjectDiscovery)).with_version(env!("CARGO_PKG_VERSION")).with_configurations(Box::new(TomlConfigurationReader))
}

/// The use cases of `ward integrate` and `ward hook`.
fn agent_services(executor: &Rc<ProcessCommandExecutor>) -> AgentServices {
    let detector: Rc<dyn ProjectInspection> = Rc::new(FileSystemProjectInspection);
    let adapters: Rc<[Box<dyn AgentIntegration>]> = Rc::from(integrations());
    AgentServices {
        integrations: IntegrationService::new(Rc::clone(&detector), adapters),
        prompt_tables: PromptHookConfiguration::new(Rc::clone(&detector), Box::new(FileConfigurationStorage), Rc::new(OwnedSectionWriter)),
        scope: HookScope::new(Rc::clone(&detector), Rc::new(FileSystemProjectDiscovery), Box::new(GitProjectChanges::new(executor.clone())), Box::new(FilePathExistence)),
        learning: LearningService::new(Box::new(JsonLearningStore), Box::new(system_instant)),
        console: Box::new(ProcessConsole),
    }
}

/// The use cases of `ward doctor`.
fn doctor_services(executor: &Rc<ProcessCommandExecutor>) -> DoctorServices {
    let toolchains = ToolchainPorts { runtime_jdk: Box::new(ProcessRuntimeJdk::new(executor.clone())), xcode: Box::new(ProcessXcodeInspection::new(executor.clone())), pins: Box::new(BuildFilePins) };
    let service = DoctorService::new(Rc::new(FileSystemProjectInspection), Box::new(SystemEnvironmentInspection::new(executor.clone())), Box::new(TomlConfigurationReader), Rc::from(integrations()), toolchains);
    let set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let opted_out = set(OPT_OUT);
    let host = UpdateHost { interactive: std::io::stdin().is_terminal() && std::io::stdout().is_terminal(), ci: set("CI"), opted_out };
    let cache = FileUpdateCheckCache::for_user(std::env::var("XDG_CACHE_HOME").ok(), &std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default());
    let now = || SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
    let notice = UpdateNotice::new(env!("CARGO_PKG_VERSION"), Box::new(GithubReleaseLookup::github()), Box::new(cache), Box::new(now), host, Box::new(installation_inspection()));
    DoctorServices { service, updates: UpdateCheck::new(env!("CARGO_PKG_VERSION"), Box::new(GithubReleaseLookup::github()), opted_out, Box::new(installation_inspection())), notice }
}

/// How the running binary was installed, read from its own path.
fn installation_inspection() -> FileSystemInstallationInspection {
    FileSystemInstallationInspection::new(std::env::current_exe().ok(), std::env::consts::OS, std::env::consts::ARCH, PathBuf::from("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_names_only_a_command_of_ward() {
        let command = |args: &[&str]| command_of(&args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>());
        assert_eq!(command(&["--verbose", "check", "--path", "secret.rs"]), Some("check"));
        assert_eq!(command(&["/home/jane", "check"]), None);
        assert_eq!(command(&["telemetry", "send"]), None);
        assert_eq!(command(&[]), None);
    }
}
