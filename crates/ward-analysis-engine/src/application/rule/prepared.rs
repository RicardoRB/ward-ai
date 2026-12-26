//! A rule compiled once up front, with the languages it runs on.
use super::body::RuleBody;
use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use crate::domain::rule::{
    CompiledRule, FactNeed, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatcher, RuleNotRun,
};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// The rule is none when it was not run or failed to compile.
pub(super) struct PreparedRule {
    pub(super) rule: Option<Box<dyn CompiledRule>>,
    pub(super) runnable: Vec<AnalysisLanguage>,
    /// What the rule reads from the type facts.
    pub(super) need: FactNeed,
    /// Whether the rule may read the trees of the files around a unit.
    pub(super) reads_trees: bool,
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
    // A rule that reads types runs without them: it reports nothing where a fact is unknown.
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
            need: FactNeed::none(),
            reads_trees: false,
        };
    }
    let rule = compile(definition, matcher, collector);
    let need = rule.as_ref().map_or_else(FactNeed::none, |rule| rule.needs());
    let reads_trees = rule.is_some() && reads_trees(definition);
    PreparedRule { rule, runnable, need, reads_trees }
}

/// A taint rule whose check is not the taint analysis, which reads graphs only, asks for the files
/// around a unit to read their trees, as a check of markup does.
fn reads_trees(definition: &RuleDefinition) -> bool {
    definition.capability() == RuleCapability::Taint
        && RuleBody::parse(definition.body()).ok().and_then(|mut body| body.take_string("check")).as_deref() != Some("taint")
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
