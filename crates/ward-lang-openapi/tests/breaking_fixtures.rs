//! The fixtures of the breaking-change rules under
//! `ward-cli/src/test/resources/breaking-rules/openapi/<check id>/`: `base.yaml`, `revision.yaml`
//! (the violating pair), `passing.yaml` (a compatible revision of the base), `expected.txt` (one
//! `line:column` per finding of the rule in the revision) and `oasdiff.txt` (the error-level results
//! of the real oasdiff run on the violating pair, as tab-separated check id, method and path).
use std::fs;
use std::path::{Path, PathBuf};
use ward_lang_openapi::domain::breaking::{self, BreakingFinding, CivilDate, DocumentPair};
use ward_lang_openapi::domain::document::{OpenApiDocument, load};

const BASE: &str = "base.yaml";
const PREFIX: &str = "ward:openapi/";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-cli/src/test/resources/breaking-rules/openapi")
}

fn names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root())
        .expect("the fixture folder exists")
        .map(|entry| entry.expect("a readable entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn load_document(directory: &Path, file: &str) -> OpenApiDocument {
    let result = load(file, &|path| fs::read_to_string(directory.join(path)).ok());
    assert!(
        result.errors.is_empty(),
        "load errors of {}/{file}: {:?}",
        directory.display(),
        result.errors
    );
    result.document.expect("a loaded document")
}

/// Runs every rule on the pair and keeps the findings of `id`, or all when it is empty.
fn findings(directory: &Path, revision: &str, id: &str) -> Vec<BreakingFinding> {
    let today = CivilDate::new(2026, 11, 12).expect("a valid day");
    let pair = DocumentPair::new(
        load_document(directory, BASE),
        load_document(directory, revision),
        today,
    );
    breaking::run(&pair)
        .into_iter()
        .filter(|finding| id.is_empty() || finding.rule_id() == id)
        .collect()
}

fn position(finding: &BreakingFinding) -> String {
    let anchor = finding.at().anchor();
    format!("{}:{}", anchor.start_line(), anchor.start_column())
}

fn operation(finding: &BreakingFinding) -> String {
    format!(
        "{}\t{}\t{}",
        &finding.rule_id()[PREFIX.len()..],
        finding.method(),
        finding.path()
    )
}

fn lines(file: &Path) -> Vec<String> {
    let text = fs::read_to_string(file).expect("a readable fixture file");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

fn oasdiff(directory: &Path, name: &str) -> Vec<String> {
    let mut found: Vec<String> = lines(&directory.join("oasdiff.txt"))
        .into_iter()
        .filter(|line| line.starts_with(&format!("{name}\t")))
        .collect();
    found.sort();
    found
}

#[test]
fn every_fixture_directory_belongs_to_a_rule() {
    let ids: Vec<String> = breaking::all().iter().map(|rule| rule.id().to_owned()).collect();
    let mut expected: Vec<String> = names().iter().map(|name| format!("{PREFIX}{name}")).collect();
    let mut rules = ids;
    rules.sort();
    expected.sort();
    assert_eq!(rules, expected);
}

#[test]
fn the_violating_pairs_yield_the_expected_findings_of_that_rule_only() {
    let mut failures = Vec::new();
    for name in names() {
        let directory = root().join(&name);
        let own = findings(&directory, "revision.yaml", &format!("{PREFIX}{name}"));
        let positions: Vec<String> = own.iter().map(position).collect();
        if positions != lines(&directory.join("expected.txt")) {
            failures.push(format!("{name}: positions {positions:?}"));
        }
        let mut operations: Vec<String> = own.iter().map(operation).collect();
        operations.sort();
        if operations != oasdiff(&directory, &name) {
            failures.push(format!("{name}: operations {operations:?}"));
        }
    }
    assert!(failures.is_empty(), "{} fixtures differ:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn the_passing_pairs_and_the_base_against_itself_yield_nothing() {
    let mut failures = Vec::new();
    for name in names() {
        let directory = root().join(&name);
        for revision in ["passing.yaml", BASE] {
            let found = findings(&directory, revision, "");
            if !found.is_empty() {
                let ids: Vec<&str> = found.iter().map(BreakingFinding::rule_id).collect();
                failures.push(format!("{name} against {revision}: {ids:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{} fixtures differ:\n{}", failures.len(), failures.join("\n"));
}
