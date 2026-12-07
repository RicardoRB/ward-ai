//! The catalog contract of the breaking-change rules (the rows of `testdata/catalog/oasdiff.toml`
//! and their OpenAPI status): an implemented row has exactly one rule and a fixture folder, every
//! rule has a row, and a row that is not implemented has a category and says why. The fixtures
//! themselves are run by `breaking_fixtures.rs`.
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};
use ward_lang_openapi::domain::breaking;

const ISSUE: &str = "#523";

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn table(relative: &str) -> Table {
    let text = fs::read_to_string(testdata().join(relative)).expect(relative);
    text.parse().expect(relative)
}

/// The rows that follow oasdiff, each with its OpenAPI status.
fn rows() -> Vec<(Table, Value)> {
    let status = table("catalog/status/openapi/oasdiff.toml");
    let rows = table("catalog/oasdiff.toml");
    rows.get("rule")
        .and_then(Value::as_array)
        .expect("rows")
        .iter()
        .filter_map(Value::as_table)
        .filter(|row| row.contains_key("oasdiff"))
        .map(|row| {
            let name = row.get("name").and_then(Value::as_str).expect("name");
            let state = status.get(name).cloned().unwrap_or_else(|| panic!("no openapi status for {name}"));
            (row.clone(), state)
        })
        .collect()
}

fn name(row: &Table) -> String {
    row.get("name").and_then(Value::as_str).expect("name").to_owned()
}

fn implemented() -> Vec<String> {
    let mut names: Vec<String> = rows().iter().filter(|(_, state)| state.as_str() == Some("implemented")).map(|(row, _)| name(row)).collect();
    names.sort();
    names
}

#[test]
fn every_implemented_row_has_exactly_one_rule_and_every_rule_has_a_row() {
    let expected: Vec<String> = implemented().iter().map(|name| format!("ward:openapi/{name}")).collect();
    let mut rules: Vec<String> = breaking::all().iter().map(|rule| rule.id().to_owned()).collect();
    rules.sort();
    assert_eq!(rules, expected);
}

#[test]
fn a_row_that_is_not_implemented_has_a_category_and_a_reason_or_an_issue() {
    let mut failures = Vec::new();
    for (row, state) in rows() {
        let name = name(&row);
        if row.get("category").and_then(Value::as_str).is_none_or(|category| category.trim().is_empty()) {
            failures.push(format!("{name}: no category"));
        }
        match state.as_str() {
            Some("implemented") => {}
            Some("not-applicable") => {
                let reason = row.get("not-applicable").and_then(|reasons| reasons.get("openapi")).and_then(Value::as_str);
                if reason.is_none_or(|reason| reason.trim().is_empty()) {
                    failures.push(format!("{name}: not-applicable without a reason"));
                }
            }
            _ => {
                if state.get("status").and_then(Value::as_str) != Some("planned") || state.get("issue").and_then(Value::as_str) != Some(ISSUE) {
                    failures.push(format!("{name}: status {state} is not planned for {ISSUE}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_fixture_directory_belongs_to_an_implemented_row() {
    let mut folders: Vec<String> = fs::read_dir(testdata().join("breaking-rules/openapi"))
        .expect("fixture folder")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    folders.sort();
    assert_eq!(folders, implemented());
}
