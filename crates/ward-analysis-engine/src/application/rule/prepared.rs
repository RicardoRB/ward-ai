//! A rule compiled once up front, with the languages it runs on.
use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use crate::domain::rule::{
    CompiledRule, FactNeed, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatcher, RuleNotRun,
};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};

/// The rule is none when it was not run or failed to compile.
pub(super) struct PreparedRule {
    pub(super) rule: Option<Box<dyn CompiledRule>>,
    pub(super) runnable: Vec<AnalysisLanguage>,
    /// What the rule reads from the type facts.
    pub(super) need: FactNeed,
}

pub(super) type Support = BTreeMap<AnalysisLanguage, FrontendSupport>;

/// Prepares `rules` for a run over `units`; a rule that a frontend cannot serve is recorded as not
/// run. A rule of no language of `units` is compiled, so that its errors are recorded, and not held,
/// except a rule of the project: the patterns of every language would else be held (#1395).
pub(super) fn prepare_all(
    rules: &[RuleDefinition],
    units: &[SourceUnit],
    support: &Support,
    matcher: &dyn RuleMatcher,
    collector: &mut RuleRunCollector,
) -> Vec<PreparedRule> {
    let present: BTreeSet<AnalysisLanguage> = units.iter().map(SourceUnit::language).collect();
    rules
        .iter()
        .filter(|rule| rule.capability() != RuleCapability::Text)
        .map(|rule| {
            let runs = rule.languages().iter().any(|language| present.contains(language));
            held(prepare(rule, support, matcher, runs, collector), &present)
        })
        .collect()
}

/// `prepared` without its compiled rule when no unit can run it.
fn held(mut prepared: PreparedRule, present: &BTreeSet<AnalysisLanguage>) -> PreparedRule {
    if !prepared.runnable.iter().any(|language| present.contains(language)) {
        prepared.rule = prepared.rule.filter(|rule| rule.is_project());
    }
    prepared
}

fn provides(support: Option<&FrontendSupport>, capability: RuleCapability) -> bool {
    // A rule that reads types runs without them: it reports nothing where a fact is unknown.
    support.is_some_and(|support| capability == RuleCapability::Types || support.provides(capability))
}

/// Whether the frontends of `support` serve `definition` in every one of its languages, so that a
/// run prepares it.
pub(super) fn is_served(definition: &RuleDefinition, support: &Support) -> bool {
    definition.capability() != RuleCapability::Text && definition.languages().iter().all(|language| provides(support.get(language), definition.capability()))
}

fn prepare(
    definition: &RuleDefinition,
    support: &Support,
    matcher: &dyn RuleMatcher,
    runs: bool,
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
            need: FactNeed::none(),
        };
    }
    let rule = compile(definition, matcher, runs, collector);
    let need = rule.as_ref().map_or_else(FactNeed::none, |rule| rule.needs());
    PreparedRule { rule, runnable, need }
}

fn compile(
    definition: &RuleDefinition,
    matcher: &dyn RuleMatcher,
    runs: bool,
    collector: &mut RuleRunCollector,
) -> Option<Box<dyn CompiledRule>> {
    let compiled = if runs { matcher.compile_held(definition) } else { matcher.compile(definition) };
    match compiled {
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
