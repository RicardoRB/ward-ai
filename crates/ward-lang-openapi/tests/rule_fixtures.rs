//! Runs every lint rule over the fixtures in `ward-cli/src/test/resources/rules/openapi`: a
//! violating document reports the positions of `expected*.txt` and the messages of `messages*.txt`
//! (one `line:column`, a tab and the message per finding, as `spectral lint` printed them), and a
//! passing document reports nothing.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use ward_lang_openapi::domain::document::load;
use ward_lang_openapi::domain::rule::{OpenApiFinding, all};

const ENTRY: &str = "api.yaml";
const MIN_CASES: usize = 150;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-cli/src/test/resources/rules/openapi")
}

/// The findings of `rule` over the text, as the project check reports them: without repeats.
fn run(rule: fn(&ward_lang_openapi::domain::document::OpenApiDocument) -> Vec<OpenApiFinding>, text: &str) -> Result<Vec<OpenApiFinding>, String> {
    let source = text.to_owned();
    let loaded = load(ENTRY, &|path| (path == ENTRY).then(|| source.clone()));
    let document = loaded.document.ok_or_else(|| {
        loaded.errors.iter().map(|error| error.describe()).collect::<Vec<_>>().join("; ")
    })?;
    let mut seen = BTreeSet::new();
    Ok(rule(&document)
        .into_iter()
        .filter(|finding| seen.insert(format!("{finding:?}")))
        .collect())
}

fn positions(findings: &[OpenApiFinding]) -> Vec<String> {
    let mut lines: Vec<String> = findings
        .iter()
        .map(|finding| format!("{}:{}", finding.span.start_line(), finding.span.start_column()))
        .collect();
    lines.sort();
    lines
}

fn reported(findings: &[OpenApiFinding]) -> Vec<String> {
    let mut lines: Vec<String> = findings
        .iter()
        .map(|finding| {
            format!("{}:{}\t{}", finding.span.start_line(), finding.span.start_column(), finding.message)
        })
        .collect();
    lines.sort();
    lines
}

fn lines(path: &Path) -> Vec<String> {
    let mut lines: Vec<String> = fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    lines.sort();
    lines
}

fn check_violating(name: &str, directory: &Path, file: &str, failures: &mut Vec<String>) {
    let suffix = file.trim_start_matches("violating").trim_end_matches(".yaml");
    let text = fs::read_to_string(directory.join(file)).unwrap_or_default();
    let rule = all()[name];
    match run(rule, &text) {
        Err(error) => failures.push(format!("{name}/{file}: does not load: {error}")),
        Ok(findings) => {
            let expected = directory.join(format!("expected{suffix}.txt"));
            if positions(&findings) != lines(&expected) {
                failures.push(format!(
                    "{name}/{file}: positions {:?}, expected {:?}",
                    positions(&findings),
                    lines(&expected)
                ));
            }
            let messages = directory.join(format!("messages{suffix}.txt"));
            if messages.exists() && reported(&findings) != lines(&messages) {
                failures.push(format!(
                    "{name}/{file}: messages {:#?}, expected {:#?}",
                    reported(&findings),
                    lines(&messages)
                ));
            }
        }
    }
}

fn check_passing(name: &str, directory: &Path, file: &str, failures: &mut Vec<String>) {
    let text = fs::read_to_string(directory.join(file)).unwrap_or_default();
    match run(all()[name], &text) {
        Err(error) => failures.push(format!("{name}/{file}: does not load: {error}")),
        Ok(findings) if !findings.is_empty() => {
            failures.push(format!("{name}/{file}: expected nothing, got {:#?}", reported(&findings)));
        }
        Ok(_) => {}
    }
}

#[test]
fn violating_documents_report_the_messages_of_spectral_and_passing_ones_nothing() {
    let mut failures = Vec::new();
    let mut cases = 0;
    for name in all().keys() {
        let directory = fixtures().join(name);
        let mut files: Vec<String> = fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect();
        files.sort();
        for file in files.iter().filter(|file| file.ends_with(".yaml")) {
            cases += 1;
            if file.starts_with("violating") {
                check_violating(name, &directory, file, &mut failures);
            } else if file.starts_with("passing") {
                check_passing(name, &directory, file, &mut failures);
            }
        }
    }
    assert!(cases >= MIN_CASES, "only {cases} fixture documents ran");
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_fixture_directory_is_of_a_registered_rule() {
    let mut directories: Vec<String> = fs::read_dir(fixtures())
        .expect("fixtures")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    directories.sort();
    let names: Vec<String> = all().keys().map(|name| (*name).to_owned()).collect();
    assert_eq!(directories, names);
}
