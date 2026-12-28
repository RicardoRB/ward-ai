//! The taint rules read other files only with the `TAINT` capability, which the engine looks at.
use crate::infrastructure::analysis::rule_reference::definitions;
use toml::{Table, Value};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

/// Whether the body of `rule` names the taint check.
fn is_taint_check(rule: &RuleDefinition) -> bool {
    rule.body().parse::<Table>().is_ok_and(|body| body.get("check").and_then(Value::as_str) == Some("taint"))
}

#[test]
fn every_rule_with_the_taint_check_declares_the_taint_capability() {
    let rules: Vec<RuleDefinition> = definitions().into_iter().filter(is_taint_check).collect();
    assert!(rules.iter().any(|rule| rule.id() == "ward:swift/command-injection"), "the taint rules are found");
    let missing: Vec<&str> = rules.iter().filter(|rule| rule.capability() != RuleCapability::Taint).map(RuleDefinition::id).collect();
    assert!(missing.is_empty(), "rules with check = \"taint\" must declare capability = \"TAINT\": {missing:?}");
}
