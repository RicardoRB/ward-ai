//! The project checks of the Swift rules that read what another file declares or does.

mod common;

use common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

/// The `file:line` of each finding of `rule` over the files.
fn found(rule: &str, files: &[(&str, &str)]) -> Vec<String> {
    let units: Vec<_> =
        files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Swift, *text).expect("unit")).collect();
    let chosen: Vec<_> = rules().into_iter().filter(|definition| definition.id() == rule).collect();
    let (runner, frontends) = engine(CheckRegistry::new(swift_providers(parse_fragment)).expect("registry"));
    runner
        .run_project(&units, &frontends, &chosen)
        .iter()
        .map(|finding| format!("{}:{}", finding.file().unwrap_or_default(), finding.line().unwrap_or(0)))
        .collect()
}

const ASYNC: &str = "ward:swift/async-without-await";

#[test]
fn a_function_that_another_file_passes_by_name_keeps_its_async() {
    let jobs = "struct Jobs {\n    static func load() async {}\n}\nfunc save() async {}\n";
    assert_eq!(found(ASYNC, &[("Jobs.swift", jobs)]), ["Jobs.swift:2", "Jobs.swift:4"]);
    let user = "func start() {\n    run(Jobs.load)\n    let handler = save\n}\n";
    assert!(found(ASYNC, &[("Jobs.swift", jobs), ("User.swift", user)]).is_empty());
}

#[test]
fn a_bare_name_in_a_type_does_not_cover_the_function_of_another_type() {
    let jobs = "struct First {\n    func load() async {}\n}\n";
    let user = "struct Second {\n    func load() async {}\n    func start() { run(load) }\n}\n";
    assert_eq!(found(ASYNC, &[("Jobs.swift", jobs), ("User.swift", user)]), ["Jobs.swift:2"]);
}

#[test]
fn an_enum_witnesses_the_async_requirement_of_its_protocol() {
    let files = [("P.swift", "protocol Loading {\n    func load() async\n}\n"), ("E.swift", "enum Source: Loading {\n    case one\n    func load() async {}\n}\n")];
    assert!(found(ASYNC, &files).is_empty());
}
