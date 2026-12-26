//! The planned-status contract: a planned pair names an issue of a roadmap and has no rule yet.
use crate::infrastructure::analysis::rule_reference::{Status, catalog, definitions};
use std::collections::BTreeSet;
use super::{implemented, planned};
use ward_analysis_engine::domain::language::key;
use ward_analysis_engine::domain::rule::RuleDefinition;

const FIRST_STYLE_ISSUE: u32 = 283;
const LAST_STYLE_ISSUE: u32 = 301;
const FIRST_TOOL_ISSUE: u32 = 308;
const LAST_TOOL_ISSUE: u32 = 341;
/// Per-language issues split from the multi-language ones when the roadmaps were split.
const FIRST_SPLIT_ISSUE: u32 = 446;
const LAST_SPLIT_ISSUE: u32 = 453;
/// The C# rules that story C4 left planned.
const FIRST_CSHARP_ISSUE: u32 = 677;
const LAST_CSHARP_ISSUE: u32 = 680;
/// The Java rules that upstream tool upgrades added after the Java roadmaps closed.
const UPSTREAM_UPGRADE_ISSUE: u32 = 932;
/// Issues split out of roadmaps #455 and #457, the OpenAPI lint (#522) and breaking-change (#523)
/// rules, and the Rust rules that story R4 left planned (#681 types, #682 syntax, #683 Cargo.toml).
/// The issues of the security rows per language, #1084 to #1091 (epic #1092), and the rows that need
/// facts the per-file analysis does not have yet, #1230 to #1236 and #1247 (#1222).
const ENGINE_ISSUES: [u32; 29] = [
    462, 466, 522, 523, 538, 681, 682, 683, UPSTREAM_UPGRADE_ISSUE, 1084, 1085, 1086, 1087, 1088, 1089, 1090, 1091, 1230, 1231, 1232, 1233, 1234, 1235, 1296, 1236, 1247, 1276, 1281, 1297,
];

fn planned_issue(status: &Status) -> Option<u32> {
    match status {
        Status::Planned(issue) => Some(issue[1..].parse().expect("issue number")),
        _ => None,
    }
}

fn roadmap_issue(number: u32) -> bool {
    (FIRST_STYLE_ISSUE..=LAST_STYLE_ISSUE).contains(&number)
        || (FIRST_TOOL_ISSUE..=LAST_TOOL_ISSUE).contains(&number)
        || (FIRST_SPLIT_ISSUE..=LAST_SPLIT_ISSUE).contains(&number)
        || (FIRST_CSHARP_ISSUE..=LAST_CSHARP_ISSUE).contains(&number)
        || ENGINE_ISSUES.contains(&number)
}

#[test]
fn every_planned_pair_names_an_issue_of_a_roadmap() {
    let mut problems = Vec::new();
    for row in catalog() {
        for language in row.languages(planned) {
            let issue = planned_issue(row.status(language)).expect("planned");
            if !roadmap_issue(issue) {
                problems.push(format!("{} in {} names #{issue}", row.name, key(language)));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_planned_pair_has_no_rule_definition_yet() {
    let definitions = definitions();
    let ids: BTreeSet<&str> = definitions.iter().map(RuleDefinition::id).collect();
    let shipped: Vec<String> = catalog()
        .iter()
        .flat_map(|row| row.languages(planned).into_iter().map(|language| row.id_for(language)))
        .filter(|id| ids.contains(id.as_str()))
        .collect();
    assert!(shipped.is_empty(), "planned but shipped: {shipped:#?}");
}

#[test]
fn every_row_without_an_implemented_rule_has_a_category_and_a_planned_language() {
    let problems: Vec<String> = catalog()
        .iter()
        .filter(|row| !row.breaking() && row.text.is_none() && row.languages(implemented).is_empty())
        .filter(|row| row.category.trim().is_empty() || row.languages(planned).is_empty())
        .map(|row| row.name.clone())
        .collect();
    assert!(problems.is_empty(), "rows without category or planned language: {problems:#?}");
}

#[test]
fn a_planned_row_generated_from_a_checkstyle_check_goes_to_a_style_issue() {
    let mut problems = Vec::new();
    for row in catalog().iter().filter(|row| row.counterparts.contains_key("checkstyle")) {
        for language in row.languages(planned) {
            let issue = planned_issue(row.status(language)).expect("planned");
            if issue != UPSTREAM_UPGRADE_ISSUE && !(FIRST_STYLE_ISSUE..=LAST_STYLE_ISSUE).contains(&issue) {
                problems.push(format!("{} in {} names #{issue}", row.name, key(language)));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
