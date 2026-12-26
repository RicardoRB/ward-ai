//! The tests of the command line parser, through `parse`.

use super::init::Approval;
use super::*;
use crate::domain::finding::SeverityThreshold;

#[test]
fn max_findings_all_is_zero_and_rule_may_repeat_or_list_ids() {
    assert_eq!(check("check --max-findings all").max_findings, Some(0));
    assert_eq!(check("check --rule a --rule b,c").rules, ["a", "b", "c"]);
}

#[test]
fn scope_production_is_read_and_anything_else_is_rejected() {
    assert_eq!(check("check").scope, ScopeFilter::All);
    assert_eq!(check("check --scope production").scope, ScopeFilter::Production);
    assert_eq!(check("check --scope=ALL").scope, ScopeFilter::All);
    assert_eq!(
        message("check --scope loud"),
        "Invalid value for option '--scope': cannot convert 'loud' to Scope (java.lang.IllegalArgumentException: expected all or production)"
    );
}

#[test]
fn the_document_commands_read_directory_output_scopes_and_the_sbom_name() {
    let Action::Sbom(sbom) = action("sbom -C /p -o out.json --scopes runtime,test --scopes provided --name app") else { panic!("an sbom action") };
    assert_eq!(sbom.directory, Some(PathBuf::from("/p")));
    assert_eq!((sbom.output, sbom.name), (Some(PathBuf::from("out.json")), Some("app".to_owned())));
    assert_eq!(sbom.scopes, ["runtime", "test", "provided"]);
    let Action::Licenses(licenses) = action("licenses --output=n.txt") else { panic!("a licenses action") };
    assert_eq!((licenses.output, licenses.name, licenses.scopes), (Some(PathBuf::from("n.txt")), None, Vec::new()));
    assert!(matches!(action("licenses --name x"), Action::Error { topic: Topic::Licenses, .. }));
    assert!(matches!(action("sbom --nope"), Action::Error { topic: Topic::Sbom, .. }));
    assert_eq!(action("sbom -V"), Action::Version);
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn action(line: &str) -> Action {
    parse(&words(line), None).action
}

fn message(line: &str) -> String {
    match action(line) {
        Action::Error { message, .. } => message,
        other => panic!("not an error: {other:?}"),
    }
}

fn check(line: &str) -> CheckArgs {
    match action(line) {
        Action::Check(args) => args,
        other => panic!("not a check: {other:?}"),
    }
}

#[test]
fn the_root_takes_help_version_verbose_and_a_command() {
    assert_eq!(action(""), Action::Usage(Topic::Root));
    assert_eq!(action("-h"), Action::Help(Topic::Root));
    assert_eq!(action("--help check"), Action::Help(Topic::Root));
    assert_eq!(action("-V"), Action::Version);
    assert_eq!(action("-hV"), Action::Help(Topic::Root));
    assert_eq!(action("--version check"), Action::Version);
    assert!(parse(&words("--verbose check"), None).verbose);
    assert!(parse(&words("check --verbose"), None).verbose);
    assert!(!parse(&words("check"), None).verbose);
    assert_eq!(action("init --gate mypy,pytest --integration none -C app --ci github --yes"), Action::Init(InitArgs { directory: Some(PathBuf::from("app")), gates: vec!["mypy".into(), "pytest".into()], integrations: vec!["none".into()], approval: Approval { yes: true, ..Approval::default() }, ci: Some("github".into()), ..InitArgs::default() }));
    assert_eq!(action("init -V"), Action::Silent(0));
    assert_eq!(action("doctor -C app"), Action::Doctor(Some(PathBuf::from("app"))));
    assert_eq!(action("doctor -V"), Action::Silent(0));
    assert_eq!(action("hotspots"), Action::Hotspots(HotspotsArgs { directory: None, since: None, top: None, format: "text".to_owned() }));
    assert_eq!(
        action("hotspots -C d --since 6m --top 3 --format json"),
        Action::Hotspots(HotspotsArgs { directory: Some(PathBuf::from("d")), since: Some("6m".to_owned()), top: Some(3), format: "json".to_owned() })
    );
    assert_eq!(action("hotspots --help"), Action::Help(Topic::Hotspots));
    assert!(matches!(action("hotspots --top x"), Action::Error { topic: Topic::Hotspots, .. }));
    assert_eq!(action("detect"), Action::Detect(None));
    assert_eq!(action("vulnerabilities"), Action::Usage(Topic::Vulnerabilities));
    assert_eq!(action("vulnerabilities --verbose"), Action::Usage(Topic::Vulnerabilities));
    assert_eq!(action("vulnerabilities update"), Action::VulnerabilitiesUpdate(None));
    assert_eq!(action("vulnerabilities --verbose update -C d"), Action::VulnerabilitiesUpdate(Some(PathBuf::from("d"))));
    assert_eq!(action("vulnerabilities update -h"), Action::Help(Topic::VulnerabilitiesUpdate));
    assert_eq!(action("vulnerabilities update -V"), Action::Version);
    assert!(matches!(action("vulnerabilities update --nope"), Action::Error { topic: Topic::VulnerabilitiesUpdate, .. }));
    assert_eq!(message("vulnerabilities bogus"), "Unmatched argument at index 1: 'bogus'");
    assert_eq!(message("vulnerabilities --bogus"), "Unknown option: '--bogus'");
    assert_eq!(
        action("loop x --agent-command a -C d --max-iterations 2 --allow-dirty"),
        Action::Loop(LoopArgs {
            directory: Some(PathBuf::from("d")),
            task: "x".to_owned(),
            agent_command: "a".to_owned(),
            max_iterations: 2,
            timeout_seconds: 300,
            allow_dirty: true
        })
    );
    let message = |line: &str| match action(line) {
        Action::Error { message, topic: Topic::Loop } => message,
        other => panic!("{other:?}"),
    };
    assert_eq!(message("loop"), "Missing required parameter: '<task>'");
    assert_eq!(message("loop x"), "Missing required option: '--agent-command=<agentCommand>'");
    assert_eq!(message("loop x y --agent-command a"), "Unmatched argument at index 2: 'y'");
    assert_eq!(message("loop x --agent-command a --max-iterations q"), "Invalid value for option '--max-iterations': 'q' is not an int");
    assert_eq!(action("loop --help"), Action::Help(Topic::Loop));
    assert_eq!(action("loop -V"), Action::Version);
    assert_eq!(action("detect -C app"), Action::Detect(Some(PathBuf::from("app"))));
    assert_eq!(action("detect --help"), Action::Help(Topic::Detect));
    assert_eq!(action("detect -V"), Action::Version);
    assert!(matches!(action("detect --nope"), Action::Error { topic: Topic::Detect, .. }));
}

#[test]
fn root_mistakes_name_the_argument() {
    assert_eq!(message("bogus"), "Unmatched argument at index 0: 'bogus'");
    assert_eq!(message("--verbose bogus"), "Unmatched argument at index 1: 'bogus'");
    assert_eq!(message("--nope"), "Unknown option: '--nope'");
    assert_eq!(message("-x"), "Unknown option: '-x'");
}

#[test]
fn long_options_take_a_value_after_a_space_or_an_equals_sign() {
    let args = check("check --format=json --severity error --output=r.json");
    assert_eq!((args.format, args.severity), (Format::Json, SeverityThreshold::Error));
    assert_eq!(args.output, Some(PathBuf::from("r.json")));
}

#[test]
fn the_directory_has_three_short_forms() {
    for line in ["check -C d", "check -Cd", "check -C=d", "check --directory d", "check --directory=d"] {
        assert_eq!(check(line).directory, Some(PathBuf::from("d")), "{line}");
    }
}

#[test]
fn repeatable_options_collect_and_split_on_commas() {
    let args = check("check --gate a,b --gate c --profile x,y --profile z --path p --path q");
    assert_eq!(args.gates, ["a", "b", "c"]);
    assert_eq!(args.profiles, ["x", "y", "z"]);
    assert_eq!(args.paths, [PathBuf::from("p"), PathBuf::from("q")]);
}

#[test]
fn flags_and_numbers_are_read_with_their_defaults() {
    let args = check("check --fail-fast --offline --learn-after 3 --max-findings 0 --jobs auto");
    assert!(args.fail_fast && args.offline);
    assert_eq!((args.learn_after, args.max_findings, args.jobs), (Some(3), Some(0), 0));
    let plain = check("check");
    assert_eq!((plain.format, plain.severity, plain.jobs), (Format::Text, SeverityThreshold::Warning, 0), "auto by default");
    assert_eq!(parse(&words("check"), Some("4")).action, Action::Check(CheckArgs { jobs: 4, ..plain.clone() }));
    let timed = check("check --timings --trace-file run.json");
    assert_eq!((timed.detail.timings, timed.trace_file), (true, Some(PathBuf::from("run.json"))));
    assert_eq!((plain.detail.timings, plain.trace_file), (false, None));
}

#[test]
fn a_wrong_value_gets_the_message_of_its_converter() {
    assert_eq!(
        message("check --format xml"),
        "Invalid value for option '--format': cannot convert 'xml' to Format (java.lang.IllegalArgumentException: expected text, json or sarif)"
    );
    assert_eq!(
        message("check --severity loud"),
        "Invalid value for option '--severity': cannot convert 'loud' to SeverityThreshold (java.lang.IllegalArgumentException: expected error, warning or info)"
    );
    assert_eq!(
        message("check --jobs 0"),
        "Invalid value for option '--jobs': cannot convert '0' to int (java.lang.IllegalArgumentException: expected a number of at least 1, or auto)"
    );
    assert_eq!(
        message("check --jobs abc"),
        "Invalid value for option '--jobs': cannot convert 'abc' to int (java.lang.NumberFormatException: For input string: \"abc\")"
    );
    assert_eq!(
        message("check --max-findings -1"),
        "Invalid value for option '--max-findings': cannot convert '-1' to Integer (java.lang.IllegalArgumentException: expected 0 (no limit) or a positive number)"
    );
    assert_eq!(
        message("check --max-findings x"),
        "Invalid value for option '--max-findings': cannot convert 'x' to Integer (java.lang.NumberFormatException: For input string: \"x\")"
    );
    assert_eq!(message("check --learn-after abc"), "Invalid value for option '--learn-after': 'abc' is not an int");
}

#[test]
fn a_bad_jobs_environment_value_is_reported_like_the_option() {
    let parsed = parse(&words("check"), Some("many"));
    assert_eq!(
        parsed.action,
        Action::Error {
            message: "Invalid value for option '--jobs': cannot convert 'many' to int (java.lang.NumberFormatException: For input string: \"many\")".to_owned(),
            topic: Topic::Check
        }
    );
}

#[test]
fn structural_mistakes_name_the_option_or_the_argument() {
    assert_eq!(message("check --format"), "Missing required parameter for option '--format' (<format>)");
    assert_eq!(message("check --gate --fail-fast"), "Missing required parameter for option '--gate' (<name>)");
    assert_eq!(message("check -C"), "Missing required parameter for option '-C' (<dir>)");
    assert_eq!(message("check --format=json --format=text"), "option '--format' (<format>) should be specified only once");
    assert_eq!(message("check --bogus"), "Unknown option: '--bogus'");
    assert_eq!(message("check -x"), "Unknown option: '-x'");
    assert_eq!(message("check --fail-fast=yes"), "Unknown option: '--fail-fast=yes'");
    assert_eq!(message("check extra"), "Unmatched argument at index 1: 'extra'");
    assert!(matches!(action("check --"), Action::Check(_)));
    assert_eq!(message("check -- --x"), "Unmatched argument at index 2: '--x'");
}

#[test]
fn help_and_version_win_over_the_command_that_follows() {
    assert_eq!(action("check -h"), Action::Help(Topic::Check));
    assert_eq!(action("check --help --format json"), Action::Help(Topic::Check));
    assert_eq!(action("check -V"), Action::Version);
    assert_eq!(action("format -h"), Action::Help(Topic::Format));
    assert_eq!(action("sbom -h"), Action::Help(Topic::Sbom));
    assert_eq!(action("licenses --help"), Action::Help(Topic::Licenses));
    assert_eq!(action("format -V"), Action::Version);
}

#[test]
fn format_takes_paths_and_its_own_options() {
    assert_eq!(
        action("format --check -C d --format json a.py src"),
        Action::Format(FormatArgs {
            directory: Some(PathBuf::from("d")),
            check: true,
            format: "json".to_owned(),
            paths: vec![PathBuf::from("a.py"), PathBuf::from("src")],
        })
    );
    assert_eq!(
        action("format -- -odd"),
        Action::Format(FormatArgs { directory: None, check: false, format: "text".to_owned(), paths: vec![PathBuf::from("-odd")] })
    );
    assert_eq!(message("format --bogus"), "Unknown option: '--bogus'");
}

#[test]
fn telemetry_takes_one_of_its_subcommands() {
    assert_eq!(action("telemetry"), Action::Usage(Topic::Telemetry));
    assert_eq!(action("telemetry --help"), Action::Help(Topic::Telemetry));
    assert_eq!(action("telemetry status"), Action::Telemetry(TelemetryArgs::Status));
    assert_eq!(action("telemetry on --verbose"), Action::Telemetry(TelemetryArgs::On));
    assert_eq!(action("telemetry off"), Action::Telemetry(TelemetryArgs::Off));
    assert_eq!(action("telemetry send"), Action::Telemetry(TelemetryArgs::Send));
    assert_eq!(action("telemetry off -h"), Action::Help(Topic::Telemetry));
    for wrong in ["telemetry maybe", "telemetry --nope", "telemetry on now"] {
        assert!(matches!(action(wrong), Action::Error { topic: Topic::Telemetry, .. }), "{wrong}");
    }
    assert!(!super::super::help::text(Topic::Telemetry).contains("  send "));
}
