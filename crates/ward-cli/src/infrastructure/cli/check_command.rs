//! Runs a parsed command line: the usage and help paths, and `ward check`.

use super::args::{self, Action, CheckArgs, Format, ScopeFilter, Topic};
use super::integrate_command::AgentServices;
use super::doctor_command::{self, DoctorServices};
use super::{telemetry_command, init_command, hook_command, integrate_command, detect_command, document_command, hotspots_command, emit, format_command, loop_command, help, json, rules_command, sarif, text, vulnerabilities_command};
use crate::application::check_service::{CheckRunOptions, CheckService};
use crate::application::documents::Documents;
use crate::application::format::FormatService;
use crate::application::hotspots::HotspotsService;
use crate::application::learning::LearningService;
use crate::application::prompt_guard::PromptGuard;
use crate::application::quality_loop::QualityLoop;
use crate::application::rules::RulesService;
use crate::application::runner::{CheckProgress, NoProgress};
use crate::application::telemetry::{CheckRun, Telemetry};
use crate::domain::config::EDIT_PROFILE;
use crate::application::vulnerabilities::VulnerabilityDatabases;
use crate::domain::config::WardError;
use crate::domain::gate::{CheckReport, GateResult, ReportSink};
use crate::domain::learning::LearningOutcome;
use crate::domain::paths;
use std::io::Write;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::port::{FileWork, phase};
use std::path::{Path, PathBuf};

const OK: i32 = 0;
const FAILED: i32 = 1;
const ERROR: i32 = 2;

/// The use cases and ports of a run.
pub struct Services {
    pub check: CheckService,
    pub documents: Box<dyn Documents>,
    pub vulnerabilities: Box<dyn VulnerabilityDatabases>,
    pub quality_loop: QualityLoop,
    /// The guard of the agent prompt hooks.
    pub prompts: PromptGuard,
    pub rules: RulesService,
    pub hotspots: HotspotsService,
    pub format: Rc<FormatService>,
    pub sink: Box<dyn ReportSink>,
    pub version: String,
    /// Times the phases of a run, such as the report, when `--timings` or `--trace-file` asks.
    pub timing: Arc<dyn FileWork>,
    /// `ward integrate` and `ward hook`.
    pub agents: AgentServices,
    /// `ward doctor`.
    pub doctor: DoctorServices,
    /// `ward init`.
    pub init: crate::application::init::service::InitService,
    /// The raw-key menus of the init wizard.
    pub terminal: Box<dyn crate::domain::init::terminal::RawTerminal>,
    /// The usage metrics of `ward telemetry`, `check` and `init`.
    pub telemetry: Telemetry,
}

/// What the process gives a run: its directory and `$WARD_JOBS`.
pub struct Environment {
    pub directory: PathBuf,
    pub jobs: Option<String>,
}

/// Runs the command line and returns the exit code: 0 ok, 1 a gate failed, 2 an error.
pub fn run(argv: &[String], env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let parsed = args::parse(argv, env.jobs.as_deref());
    super::logging::set_verbose(parsed.verbose);
    if parsed.verbose {
        log(err, "event=command-start command=ward");
    }
    let skip = super::update_notice::skip_reason(&parsed.action);
    let code = dispatch(parsed.action, env, services, out, err);
    super::update_notice::print(skip, &services.doctor.notice, err);
    if parsed.verbose {
        log(err, &format!("event=command-complete status=completed exit={code}"));
    }
    code
}

/// The diagnostic log of `--verbose`: one line per decision, on stderr, with no argument values.
fn log(err: &mut dyn Write, event: &str) {
    emit(err, &format!("[INFO] ward_cli::infrastructure::cli: {event}\n"));
}

fn dispatch(action: Action, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match action {
        Action::Help(topic) => {
            emit(out, help::text(topic));
            OK
        }
        Action::Version => {
            emit(out, &format!("ward {}\n", services.version));
            OK
        }
        Action::Usage(topic) => {
            emit(err, help::text(topic));
            ERROR
        }
        Action::Error { message, topic } => usage_error(err, &message, topic),
        Action::Format(args) => format_command::run(&args, env, &services.format, out, err),
        Action::Loop(args) => loop_command::run(&args, env, services, out, err),
        Action::Rules(args) => rules_command::run(&args, env, services, out, err),
        Action::VulnerabilitiesUpdate(directory) => vulnerabilities_command::run(directory.as_deref(), env, services, out, err),
        Action::Detect(directory) => detect_command::run(directory.as_deref(), env, services, out),
        Action::Hotspots(args) => hotspots_command::run(&args, env, services, out, err),
        Action::Doctor(directory) => doctor_command::run(directory.as_deref(), env, services, out),
        Action::Sbom(args) => document_command::run(document_command::Kind::Sbom, &args, env, services, out, err),
        Action::Licenses(args) => document_command::run(document_command::Kind::Licenses, &args, env, services, out, err),
        Action::Init(args) => init_command::run(&args, env, services, out, err),
        Action::Integrate(args) => integrate_command::run(&args, env, services, out, err),
        Action::Hook(args) => hook_command::run(&args, env, services, out, err),
        Action::Silent(code) => code,
        Action::Telemetry(args) => telemetry_command::run(args, &services.telemetry, services.agents.console.as_ref(), out, err),
        Action::Other(name) => unavailable(err, &name),
        Action::Check(check) => run_check(&check, env, services, out, err),
    }
}

fn usage_error(err: &mut dyn Write, message: &str, topic: Topic) -> i32 {
    emit(err, &format!("{message}\n{}", help::text(topic)));
    ERROR
}

fn unavailable(err: &mut dyn Write, command: &str) -> i32 {
    emit(err, &format!("ward {command}: not available in the Rust build yet\n"));
    ERROR
}

fn fail(err: &mut dyn Write, message: &str) -> i32 {
    emit(err, &format!("ward: {message}\n"));
    ERROR
}

/// The rules between options that one option cannot check alone.
fn validate(check: &CheckArgs) -> Result<(), &'static str> {
    if check.learn_after.is_some_and(|n| n < 1) {
        return Err("--learn-after must be at least 1");
    }
    if !check.gates.is_empty() && !check.profiles.is_empty() {
        return Err("--gate cannot be combined with --profile");
    }
    if check.output.is_some() && check.format == Format::Text {
        return Err("--output requires --format json or --format sarif");
    }
    Ok(())
}

/// Prints each gate as it finishes.
struct TextProgress<'a>(&'a mut dyn Write);

impl CheckProgress for TextProgress<'_> {
    fn gate_finished(&mut self, result: &GateResult) {
        emit(self.0, &format!("{}\n", text::gate_lines(result)));
    }
}

fn run_check(check: &CheckArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if let Err(message) = validate(check) {
        return usage_error(err, message, Topic::Check);
    }
    let started = Instant::now();
    let shows_text = check.format == Format::Text || check.output.is_some();
    if shows_text {
        emit(out, &text::header(&services.version));
    }
    let result = if shows_text {
        execute(check, env, &services.check, &mut TextProgress(out))
    } else {
        execute(check, env, &services.check, &mut NoProgress)
    };
    match result {
        Ok(report) => {
            let code = phase(services.timing.as_ref(), "report", || finish(check, &report, shows_text, (&services.agents.learning, services.sink.as_ref()), out, err));
            measure(check, &report, started, &services.telemetry);
            code
        }
        Err(error) => {
            if check.format == Format::Json && check.output.is_none() {
                emit(out, &format!("{}\n", json::error(&error.0)));
            }
            fail(err, &error.0)
        }
    }
}

fn measure(check: &CheckArgs, report: &CheckReport, started: Instant, telemetry: &Telemetry) {
    let profiles: Vec<String> = check.profiles.iter().map(|profile| profile.trim().to_owned()).collect();
    let run = CheckRun {
        partial: !check.paths.is_empty() || profiles.iter().any(|profile| profile == EDIT_PROFILE),
        profiles: &profiles,
        gates_named: !check.gates.is_empty(),
        fail_fast: check.fail_fast,
        elapsed: started.elapsed(),
    };
    telemetry.check_finished(report, &run);
}

fn execute(check: &CheckArgs, env: &Environment, service: &CheckService, progress: &mut dyn CheckProgress) -> Result<CheckReport, WardError> {
    let options = CheckRunOptions {
        profiles: check.profiles.iter().map(|p| p.trim().to_owned()).collect(),
        fail_fast: check.fail_fast,
        gates: check.gates.iter().map(|g| g.trim().to_owned()).collect(),
        max_findings: check.max_findings.and_then(|max| usize::try_from(max).ok()),
        rules: check.rules.iter().map(|rule| rule.trim().to_owned()).collect(),
        offline: check.offline,
        named: Vec::new(),
        production_only: check.scope == ScopeFilter::Production,
        cache: None,
    };
    let start = check.directory.clone().unwrap_or_else(|| env.directory.clone());
    if check.paths.is_empty() {
        return service.check(&start, &options, progress);
    }
    let working = paths::normalize(&env.directory.join(&start));
    let edited: Vec<PathBuf> = check.paths.iter().map(|path| paths::normalize(&working.join(path))).collect();
    service.check_partial(&working, &edited, &options, progress)
}

/// Prints the report as the format asks, or persists it with the sink; the exit code follows the report.
fn finish(check: &CheckArgs, report: &CheckReport, shows_text: bool, ports: (&LearningService, &dyn ReportSink), out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (learner, sink) = ports;
    let learning = check.learn_after.and_then(|n| u32::try_from(n).ok()).map(|threshold| (learner.learn(report, threshold), threshold));
    if let Some((outcome, _)) = &learning {
        outcome.warnings.iter().for_each(|warning| emit(err, &format!("{warning}\n")));
    }
    let learning = learning.as_ref().map(|(outcome, threshold)| (outcome, *threshold));
    if shows_text {
        emit(out, &text::summary(report, check.severity, check.detail.low_confidence, learning.map(|(outcome, _)| outcome)));
    }
    if check.format != Format::Text {
        let published = match check.output.as_deref() {
            Some(target) => publish(&document(check, report, learning), target, sink, err),
            None => {
                stream(check, report, learning, out);
                Ok(())
            }
        };
        if let Err(code) = published {
            return code;
        }
    }
    if report.passed() { OK } else { FAILED }
}

/// The report of `--format json` or `sarif`, ending with a line break.
fn document(check: &CheckArgs, report: &CheckReport, learning: Option<(&LearningOutcome, u32)>) -> String {
    let mut document = if check.format == Format::Sarif {
        sarif::render(report, check.severity)
    } else {
        json::render(report, strict(check), check.fail_fast, check.severity, learning)
    };
    document.push('\n');
    document
}

fn strict(check: &CheckArgs) -> bool {
    check.profiles.iter().any(|profile| profile.trim() == "strict")
}

/// Prints the report to `out`; the JSON report is written as it is built, never held whole (#1300).
fn stream(check: &CheckArgs, report: &CheckReport, learning: Option<(&LearningOutcome, u32)>, out: &mut dyn Write) {
    if check.format == Format::Sarif {
        emit(out, &document(check, report, learning));
        return;
    }
    let mut buffered = std::io::BufWriter::new(&mut *out);
    let written = json::write(&mut buffered, report, (strict(check), check.fail_fast, check.severity), learning).and_then(|()| buffered.write_all(b"\n")).and_then(|()| buffered.flush());
    if written.is_err() {
        log::debug!("event=report-write-failed format=json");
    }
}

fn publish(document: &str, target: &Path, sink: &dyn ReportSink, err: &mut dyn Write) -> Result<(), i32> {
    sink.persist(target, document)
        .map_err(|_| fail(err, &format!("Cannot write report to {}.", target.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::GateStatus;
    use crate::domain::learning::{LearningLedger, LearningStore};
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use serde_json::Value;
    use std::cell::RefCell;

    struct EmptyStore;

    impl LearningStore for EmptyStore {
        fn load(&self, _: &Path) -> Result<Option<LearningLedger>, String> {
            Ok(None)
        }
        fn save(&self, _: &Path, _: &LearningLedger) -> Result<(), String> {
            Ok(())
        }
    }

    /// Keeps the documents it is asked to persist, or refuses them.
    struct FakeSink {
        refuse: bool,
        persisted: RefCell<Vec<(PathBuf, String)>>,
    }

    impl FakeSink {
        fn accepting() -> FakeSink {
            FakeSink { refuse: false, persisted: RefCell::new(Vec::new()) }
        }
    }

    impl ReportSink for FakeSink {
        fn persist(&self, target: &Path, content: &str) -> Result<(), String> {
            self.persisted.borrow_mut().push((target.to_path_buf(), content.to_owned()));
            if self.refuse { Err("disk full".to_owned()) } else { Ok(()) }
        }
    }

    struct Finished {
        code: i32,
        out: String,
        err: String,
    }

    fn check_args(options: &[&str]) -> CheckArgs {
        let argv: Vec<String> = std::iter::once("check").chain(options.iter().copied()).map(str::to_owned).collect();
        match args::parse(&argv, None).action {
            Action::Check(check) => check,
            other => panic!("not a check: {other:?}"),
        }
    }

    fn finished(options: &[&str], status: GateStatus, sink: &FakeSink) -> Finished {
        let check = check_args(options);
        let project = Project::new(PathBuf::from("/p"), Language::Rust, BuildTool::Cargo, Framework::None);
        let report = CheckReport::new(project, vec![GateResult::new("secrets", status)]);
        let learner = LearningService::new(Box::new(EmptyStore), Box::new(|| "2026-01-01T00:00:00Z".to_owned()));
        let shows_text = check.format == Format::Text || check.output.is_some();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = finish(&check, &report, shows_text, (&learner, sink), &mut out, &mut err);
        Finished { code, out: String::from_utf8(out).unwrap(), err: String::from_utf8(err).unwrap() }
    }

    fn json_of(text: &str) -> Value {
        assert!(text.ends_with("}\n"), "{text}");
        serde_json::from_str(text).expect("only JSON")
    }

    #[test]
    fn the_exit_code_follows_the_report_in_every_format() {
        let sink = FakeSink::accepting();
        for format in ["text", "json", "sarif"] {
            assert_eq!(finished(&["--format", format], GateStatus::Passed, &sink).code, OK, "{format}");
            assert_eq!(finished(&["--format", format], GateStatus::Failed, &sink).code, FAILED, "{format}");
        }
    }

    #[test]
    fn the_text_format_prints_the_summary_and_no_document() {
        let run = finished(&["--format", "text"], GateStatus::Passed, &FakeSink::accepting());
        assert!(run.out.contains("Quality Gate: PASSED"), "{}", run.out);
        assert!(!run.out.contains("schemaVersion") && run.err.is_empty());
    }

    #[test]
    fn the_json_format_streams_the_document_alone_to_standard_output() {
        let run = finished(&["--format", "json"], GateStatus::Passed, &FakeSink::accepting());
        let document = json_of(&run.out);
        assert_eq!(document["schemaVersion"], 2);
        assert_eq!(document["policies"][0]["name"], "all-gates-pass");
        assert_eq!(document["failFast"], false);
    }

    #[test]
    fn the_strict_profile_and_fail_fast_reach_the_json_document() {
        let strict = json_of(&finished(&["--format", "json", "--profile", " strict "], GateStatus::Passed, &FakeSink::accepting()).out);
        assert_eq!(strict["policies"][0]["name"], "strict");
        let other = json_of(&finished(&["--format", "json", "--profile", "ci", "--fail-fast"], GateStatus::Passed, &FakeSink::accepting()).out);
        assert_eq!(other["policies"][0]["name"], "all-gates-pass");
        assert_eq!(other["failFast"], true);
    }

    #[test]
    fn the_sarif_format_streams_a_sarif_document() {
        let run = finished(&["--format", "sarif"], GateStatus::Passed, &FakeSink::accepting());
        let document = json_of(&run.out);
        assert!(document["$schema"].as_str().is_some_and(|schema| schema.contains("sarif")), "{document}");
        assert!(document.get("schemaVersion").is_none());
    }

    #[test]
    fn an_output_target_receives_the_document_and_standard_output_the_summary() {
        let sink = FakeSink::accepting();
        let run = finished(&["--format", "json", "--output", "report.json"], GateStatus::Passed, &sink);
        let persisted = sink.persisted.borrow();
        assert_eq!(persisted.len(), 1);
        assert_eq!(persisted[0].0, PathBuf::from("report.json"));
        assert_eq!(json_of(&persisted[0].1)["schemaVersion"], 2);
        assert!(run.out.contains("Quality Gate: PASSED") && !run.out.contains("schemaVersion"), "{}", run.out);
        assert_eq!(run.code, OK);
    }

    #[test]
    fn a_sink_that_refuses_the_document_is_an_error_naming_the_target() {
        let sink = FakeSink { refuse: true, ..FakeSink::accepting() };
        let run = finished(&["--format", "sarif", "--output", "report.sarif"], GateStatus::Passed, &sink);
        assert_eq!(run.code, ERROR);
        assert_eq!(run.err, "ward: Cannot write report to report.sarif.\n");
    }
}
