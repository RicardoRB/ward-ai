//! The security rows: CWE ids from the pinned list, public sources, and a row for each security rule.
use crate::infrastructure::analysis::rule_reference::{Row, catalog, definitions, parse, read, testdata};

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::language::{all as all_languages, key};
use ward_analysis_engine::domain::rule::RuleDefinition;

const SECURITY_PAGE: &str = "security";
const CWE_LIST: &str = "catalog/security/cwe-5.0.txt";

fn pinned_cwe_ids() -> BTreeSet<String> {
    read(&testdata().join(CWE_LIST))
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.split('\t').next().unwrap_or(line).to_owned())
        .collect()
}

/// What is wrong with the security rows and with the rules of category security.
fn security_problems(rows: &[Row], cwe_ids: &BTreeSet<String>, rules: &[RuleDefinition]) -> Vec<String> {
    let mut problems = Vec::new();
    for row in rows.iter().filter(|row| row.page == SECURITY_PAGE) {
        if row.cwe.is_empty() {
            problems.push(format!("row {} has no cwe", row.name));
        }
        if row.sources.is_empty() {
            problems.push(format!("row {} has no sources", row.name));
        }
        problems.extend(
            row.cwe
                .iter()
                .filter(|id| !cwe_ids.contains(*id))
                .map(|id| format!("row {} names {id}, which is not in the pinned list", row.name)),
        );
        problems.extend(
            row.sources
                .iter()
                .filter(|source| !source.starts_with("https://"))
                .map(|source| format!("row {} has a source that is not an https URL: {source}", row.name)),
        );
    }
    let owned: BTreeSet<String> = rows.iter().flat_map(Row::implemented_ids).collect();
    problems.extend(
        rules
            .iter()
            .filter(|rule| rule.category() == "security" && !owned.contains(rule.id()))
            .map(|rule| format!("rule {} has no catalog row", rule.id())),
    );
    problems.extend(category_problems(rows, rules));
    problems
}

/// The rules of a row that names a weakness (`cwe`) whose category is not security, so their findings
/// would land in another gate and leave the security gate green.
fn category_problems(rows: &[Row], rules: &[RuleDefinition]) -> Vec<String> {
    rows.iter()
        .filter(|row| !row.cwe.is_empty())
        .flat_map(|row| row.implemented_ids().into_iter().map(move |id| (row, id)))
        .filter_map(|(row, id)| {
            let rule = rules.iter().find(|rule| rule.id() == id)?;
            (rule.category() != "security").then(|| {
                format!("rule {id} of row {}, which names a cwe, has category {}", row.name, rule.category())
            })
        })
        .collect()
}

/// The security rows that lack a status line (a row, status file or not-applicable entry) in a language
/// whose source or manifests Ward analyses; an omitted language would otherwise read as not applicable.
fn security_status_problems(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.page == SECURITY_PAGE)
        .flat_map(|row| {
            all_languages()
                .into_iter()
                .filter(|language| *language != AnalysisLanguage::OpenApi && !row.statuses.contains_key(language))
                .map(|language| format!("row {} has no status line in {}", row.name, key(language)))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn every_security_row_has_a_status_line_in_every_analysed_language() {
    let problems = security_status_problems(&catalog());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_security_row_without_a_status_line_in_a_language_is_rejected() {
    let rows = parse(
        "catalog/security.toml",
        "[[rule]]\nname = \"xss\"\nstatus = { java = \"implemented\" }\n",
    );
    let problems = security_status_problems(&rows);
    assert!(problems.contains(&"row xss has no status line in python".to_owned()));
    assert!(!problems.iter().any(|problem| problem.ends_with("in java") || problem.ends_with("in openapi")));
}

fn security_row(source: &str, cwe: &str, sources: &str) -> Vec<Row> {
    parse(source, &format!("[[rule]]\nname = \"xss\"\nstatus = {{ java = \"implemented\" }}\ncwe = [{cwe}]\nsources = [{sources}]\n"))
}

fn two_cwe_ids() -> BTreeSet<String> {
    BTreeSet::from(["CWE-79".to_owned(), "CWE-89".to_owned()])
}

#[test]
fn the_catalog_satisfies_every_security_condition() {
    let problems = security_problems(&catalog(), &pinned_cwe_ids(), &definitions());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_security_row_without_cwe_or_sources_is_rejected() {
    let rows = security_row("catalog/security.toml", "", "");
    assert_eq!(security_problems(&rows, &two_cwe_ids(), &[]), ["row xss has no cwe", "row xss has no sources"]);
}

#[test]
fn a_cwe_id_outside_the_pinned_list_is_rejected() {
    let rows = security_row("catalog/security.toml", "\"CWE-79\", \"CWE-99999\"", "\"https://x\"");
    assert_eq!(
        security_problems(&rows, &two_cwe_ids(), &[]),
        ["row xss names CWE-99999, which is not in the pinned list"]
    );
}

#[test]
fn a_source_that_is_not_an_https_url_is_rejected() {
    let rows = security_row("catalog/security.toml", "\"CWE-79\"", "\"notes.txt\"");
    assert_eq!(
        security_problems(&rows, &two_cwe_ids(), &[]),
        ["row xss has a source that is not an https URL: notes.txt"]
    );
}

#[test]
fn a_row_of_another_file_needs_no_cwe() {
    let rows = security_row("catalog/pmd.toml", "", "");
    assert!(security_problems(&rows, &two_cwe_ids(), &[]).is_empty());
}

#[test]
fn a_security_rule_without_a_row_is_rejected() {
    let orphan = definitions().into_iter().find(|rule| rule.category() == "security").expect("a security rule");
    assert_eq!(
        security_problems(&[], &two_cwe_ids(), std::slice::from_ref(&orphan)),
        [format!("rule {} has no catalog row", orphan.id())]
    );
}

#[test]
fn a_rule_of_a_row_with_a_cwe_outside_the_security_category_is_rejected() {
    let style = definitions().into_iter().find(|rule| rule.category() == "style").expect("a style rule");
    let (language, name) = style.id().trim_start_matches("ward:").split_once('/').expect("a rule id");
    let rows = parse(
        "catalog/ward-own.toml",
        &format!("[[rule]]\nname = \"{name}\"\nstatus = {{ {language} = \"implemented\" }}\ncwe = [\"CWE-79\"]\n"),
    );
    assert_eq!(
        category_problems(&rows, std::slice::from_ref(&style)),
        [format!("rule {} of row {name}, which names a cwe, has category style", style.id())]
    );
    assert!(category_problems(&parse("catalog/ward-own.toml", &format!("[[rule]]\nname = \"{name}\"\nstatus = {{ {language} = \"implemented\" }}\n")), &[style]).is_empty());
}

// The pinned upstream lists, from UpstreamCoverageTest.
