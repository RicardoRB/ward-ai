//! The pinned upstream lists: every rule of every replaced tool is mapped to a row or listed out of scope.
use crate::infrastructure::analysis::rule_reference::{Row, TOOLS, catalog, check_unique, parse, read, testdata};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use toml::{Table, Value};

const OUT_OF_SCOPE: &str = "-out-of-scope.toml";

fn upstream_files() -> Vec<(String, PathBuf)> {
    let mut files: Vec<(String, PathBuf)> = fs::read_dir(testdata().join("catalog/upstream"))
        .expect("upstream lists")
        .map(|entry| entry.expect("entry"))
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        // clean-room: never open a file derived from a Semgrep rule
        .filter(|(name, _)| !name.contains("semgrep"))
        .collect();
    files.sort();
    files
}

/// The tool of a pinned list `<tool>-<version>.txt`.
fn pinned_tool(name: &str) -> Option<&str> {
    let (tool, version) = name.strip_suffix(".txt")?.rsplit_once('-')?;
    let pinned = version.starts_with(|c: char| c.is_ascii_digit()) && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    pinned.then_some(tool)
}

/// The pinned list of each tool: its header lines and its rule ids.
fn pinned_lists() -> BTreeMap<String, (Vec<String>, BTreeSet<String>)> {
    upstream_files()
        .into_iter()
        .filter_map(|(name, path)| {
            let tool = pinned_tool(&name)?.to_owned();
            let text = read(&path);
            let header = text.lines().filter(|line| line.starts_with('#')).map(str::to_owned).collect();
            let ids = text
                .lines()
                .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
                .map(|line| line.split('\t').next().unwrap_or(line).to_owned())
                .collect();
            Some((tool, (header, ids)))
        })
        .collect()
}

fn pinned() -> BTreeMap<String, BTreeSet<String>> {
    pinned_lists().into_iter().map(|(tool, (_, ids))| (tool, ids)).collect()
}

/// The out-of-scope rules of each tool, each with its reason.
fn out_of_scope() -> BTreeMap<String, BTreeMap<String, String>> {
    upstream_files()
        .into_iter()
        .filter_map(|(name, path)| {
            let tool = name.strip_suffix(OUT_OF_SCOPE)?.to_owned();
            let toml: Table = read(&path).parse().unwrap_or_else(|error| panic!("{name} is not valid TOML: {error}"));
            let mut reasons = BTreeMap::new();
            for group in toml.get("group").and_then(Value::as_array).into_iter().flatten() {
                let reason = group.get("reason").and_then(Value::as_str).unwrap_or_default();
                for rule in group.get("rules").and_then(Value::as_array).into_iter().flatten() {
                    reasons.insert(rule.as_str().unwrap_or_default().to_owned(), reason.to_owned());
                }
            }
            Some((tool, reasons))
        })
        .collect()
}

/// Every pinned rule must be in exactly one row or out of scope with a reason, and every rule a row
/// or an out-of-scope file names must be pinned.
fn upstream_problems(
    rows: &[Row],
    pinned: &BTreeMap<String, BTreeSet<String>>,
    out_of_scope: &BTreeMap<String, BTreeMap<String, String>>,
) -> Vec<String> {
    let empty = BTreeMap::new();
    let mut problems = Vec::new();
    for (tool, rules) in pinned {
        let mapped: BTreeSet<&String> = rows.iter().filter_map(|row| row.counterparts.get(tool)).flatten().collect();
        let excluded = out_of_scope.get(tool).unwrap_or(&empty);
        for rule in rules {
            match (mapped.contains(rule), excluded.contains_key(rule)) {
                (false, false) => problems.push(format!("{tool} rule '{rule}' is neither in a catalog row nor out of scope")),
                (true, true) => problems.push(format!("{tool} rule '{rule}' is in a catalog row and out of scope")),
                _ => {}
            }
        }
        for row in rows {
            for rule in row.counterparts.get(tool).into_iter().flatten().filter(|rule| !rules.contains(*rule)) {
                problems.push(format!("row '{}' names the {tool} rule '{rule}', which is not in the pinned list", row.name));
            }
        }
        for (rule, reason) in excluded {
            if !rules.contains(rule) {
                problems.push(format!("{tool} out-of-scope rule '{rule}' is not in the pinned list"));
            }
            if reason.trim().is_empty() {
                problems.push(format!("{tool} out-of-scope rule '{rule}' has no reason"));
            }
        }
    }
    problems
}

const UPSTREAM_ROWS: &str = "[[rule]]\nname = \"method-length\"\ncategory = \"sizes\"\nstatus = { java = \"planned\" }\nissues = { java = \"#284\" }\ncheckstyle = [\"MethodLength\"]\nruff = [\"PLR0915\"]\n";

fn upstream_rows() -> Vec<Row> {
    let rows = parse("test.toml", UPSTREAM_ROWS);
    check_unique(&rows);
    rows
}

fn tool_rules(tool: &str, rules: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    BTreeMap::from([(tool.to_owned(), rules.iter().map(|rule| (*rule).to_owned()).collect())])
}

fn reasons(tool: &str, rule: &str, reason: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    BTreeMap::from([(tool.to_owned(), BTreeMap::from([(rule.to_owned(), reason.to_owned())]))])
}

#[test]
fn every_pinned_rule_of_every_tool_is_classified() {
    let problems = upstream_problems(&catalog(), &pinned(), &out_of_scope());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn every_tool_of_the_roadmaps_has_a_pinned_list() {
    let pinned = pinned();
    let missing: Vec<&str> = TOOLS.iter().map(|(tool, _)| *tool).filter(|tool| !pinned.contains_key(*tool)).collect();
    assert!(missing.is_empty(), "tools without a pinned list: {missing:?}");
}

#[test]
fn every_pinned_list_names_its_generating_command() {
    for (tool, (header, _)) in pinned_lists() {
        assert!(
            header.iter().any(|line| line.contains("Generated") || line.contains("generated")),
            "the pinned list of {tool} does not name its generating command"
        );
    }
}

#[test]
fn a_checkstyle_check_that_is_neither_mapped_nor_excluded_fails_and_is_named() {
    let problems = upstream_problems(&upstream_rows(), &tool_rules("checkstyle", &["MethodLength", "NewCheck"]), &BTreeMap::new());
    assert_eq!(problems, ["checkstyle rule 'NewCheck' is neither in a catalog row nor out of scope"]);
}

#[test]
fn a_ruff_rule_missing_from_the_pinned_list_fails_and_names_the_row_and_the_rule() {
    let problems = upstream_problems(&upstream_rows(), &tool_rules("ruff", &["PLR0913"]), &BTreeMap::new());
    assert!(problems.contains(&"row 'method-length' names the ruff rule 'PLR0915', which is not in the pinned list".to_owned()));
    assert!(problems.contains(&"ruff rule 'PLR0913' is neither in a catalog row nor out of scope".to_owned()));
}

#[test]
fn a_rule_in_a_row_and_in_the_out_of_scope_file_fails() {
    let problems = upstream_problems(
        &upstream_rows(),
        &tool_rules("checkstyle", &["MethodLength"]),
        &reasons("checkstyle", "MethodLength", "formatting"),
    );
    assert_eq!(problems, ["checkstyle rule 'MethodLength' is in a catalog row and out of scope"]);
}

#[test]
fn an_out_of_scope_rule_needs_a_reason_and_a_pinned_name() {
    let problems = upstream_problems(&upstream_rows(), &tool_rules("checkstyle", &["MethodLength"]), &reasons("checkstyle", "Gone", " "));
    assert_eq!(
        problems,
        [
            "checkstyle out-of-scope rule 'Gone' is not in the pinned list",
            "checkstyle out-of-scope rule 'Gone' has no reason",
        ]
    );
}
