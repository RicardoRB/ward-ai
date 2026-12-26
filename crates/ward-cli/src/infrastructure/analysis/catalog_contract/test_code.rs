//! The rules that leave test code out (ADR 0001): each is listed with its reason in
//! `catalog/test-code-skip.txt`, and none is a security rule.
use crate::infrastructure::analysis::rule_reference::{definitions, read, testdata};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::RuleDefinition;

fn skips_test_code(rule: &RuleDefinition) -> bool {
    rule.body().parse::<toml::Table>().is_ok_and(|body| body.get("test-code").and_then(toml::Value::as_str) == Some("skip"))
}

fn reasons() -> BTreeMap<String, String> {
    read(&testdata().join("catalog/test-code-skip.txt"))
        .lines()
        .filter(|line| line.starts_with("ward:"))
        .map(|line| {
            let (id, reason) = line.split_once('|').unwrap_or((line, ""));
            (id.trim().to_owned(), reason.trim().to_owned())
        })
        .collect()
}

#[test]
fn every_rule_that_leaves_test_code_out_is_listed_with_its_reason_and_no_other() {
    let skipping: BTreeSet<String> = definitions().iter().filter(|rule| skips_test_code(rule)).map(|rule| rule.id().to_owned()).collect();
    let reasons = reasons();
    assert_eq!(skipping, reasons.keys().cloned().collect::<BTreeSet<_>>());
    let blank: Vec<&String> = reasons.iter().filter(|(_, reason)| reason.is_empty()).map(|(id, _)| id).collect();
    assert!(blank.is_empty(), "without a reason: {blank:?}");
}

#[test]
fn no_security_rule_leaves_test_code_out() {
    let rules = definitions();
    let security: Vec<&str> = rules.iter().filter(|rule| skips_test_code(rule) && rule.category() == "security").map(RuleDefinition::id).collect();
    assert!(security.is_empty(), "{security:?}");
}
