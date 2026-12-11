//! A rule compiled once up front, with the languages it runs on.
use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use crate::domain::rule::{
    CompiledRule, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatcher, RuleNotRun,
};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// The rule is none when it was not run or failed to compile.
pub(super) struct PreparedRule {
    pub(super) rule: Option<Box<dyn CompiledRule>>,
    pub(super) runnable: Vec<AnalysisLanguage>,
}

pub(super) type Support = BTreeMap<AnalysisLanguage, FrontendSupport>;

/// Prepares `rules`; a rule that a frontend cannot serve is recorded as not run.
pub(super) fn prepare_all(
    rules: &[RuleDefinition],
    support: &Support,
    matcher: &dyn RuleMatcher,
    collector: &mut RuleRunCollector,
) -> Vec<PreparedRule> {
    rules
        .iter()
        .filter(|rule| rule.capability() != RuleCapability::Text)
        .map(|rule| prepare(rule, support, matcher, collector))
        .collect()
}

fn provides(support: Option<&FrontendSupport>, capability: RuleCapability) -> bool {
    // A rule that reads types runs without them: it reports `low` where a fact is unknown (#1030).
    support.is_some_and(|support| capability == RuleCapability::Types || support.provides(capability))
}

fn prepare(
    definition: &RuleDefinition,
    support: &Support,
    matcher: &dyn RuleMatcher,
    collector: &mut RuleRunCollector,
) -> PreparedRule {
    let runnable: Vec<AnalysisLanguage> = definition
        .languages()
        .iter()
        .copied()
        .filter(|language| provides(support.get(language), definition.capability()))
        .collect();
    if runnable.len() != definition.languages().len() {
        log::debug!("event=rule-not-run rule={}", definition.id());
        collector.not_run(RuleNotRun {
            rule_id: definition.id().to_owned(),
            missing: definition.capability(),
        });
        return PreparedRule {
            rule: None,
            runnable: Vec::new(),
        };
    }
    PreparedRule {
        rule: compile(definition, matcher, collector),
        runnable,
    }
}

fn compile(
    definition: &RuleDefinition,
    matcher: &dyn RuleMatcher,
    collector: &mut RuleRunCollector,
) -> Option<Box<dyn CompiledRule>> {
    match matcher.compile(definition) {
        Ok(rule) => Some(rule),
        Err(_) => {
            log::debug!("event=rule-compile-failed rule={}", definition.id());
            collector.record_error(RuleExecutionError {
                rule_id: Some(definition.id().to_owned()),
                path: None,
                reason: "the rule could not be compiled".to_owned(),
            });
            None
        }
    }
}
