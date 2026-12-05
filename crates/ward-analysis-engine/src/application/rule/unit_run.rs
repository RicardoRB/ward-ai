//! Runs the prepared rules over one unit.
use super::collector::RuleRunCollector;
use super::prepared::{PreparedRule, Support};
use super::trees::UnitTree;
use crate::domain::rule::{CompiledRule, RuleDefinition, RuleExecutionError, RuleMatch};
use ward_analysis_api::domain::ir::{AnalysisFinding, FindingDetail, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{FilePhase, FileWork, time};

/// Runs every rule that covers `unit`, in rule order, over one tree and one collector.
pub(super) fn analyze_unit(
    unit: &SourceUnit,
    support: &Support,
    prepared: &[PreparedRule],
    file_work: &dyn FileWork,
) -> RuleRunCollector {
    let mut collector = RuleRunCollector::default();
    let mut tree = UnitTree::default();
    let Some(frontend) = support.get(&unit.language()) else {
        return collector;
    };
    for rule in prepared
        .iter()
        .filter(|p| p.runnable.contains(&unit.language()))
    {
        let Some(compiled) = &rule.rule else { continue };
        let id = compiled.definition().id();
        time(file_work, unit.path(), FilePhase::Analysis, id, || {
            if let Some(root) = tree.get(unit, frontend, &mut collector) {
                run_rule(compiled.as_ref(), unit, root, frontend, &mut collector);
            }
        });
    }
    collector
}

fn run_rule(
    rule: &dyn CompiledRule,
    unit: &SourceUnit,
    root: &SyntaxNode,
    frontend: &super::frontend::FrontendSupport,
    collector: &mut RuleRunCollector,
) {
    match rule.matches(root, unit) {
        Ok(matches) => report(rule.definition(), unit, root, &matches, frontend, collector),
        Err(_) => {
            log::debug!("event=rule-failed rule={}", rule.definition().id());
            collector.record_error(RuleExecutionError {
                rule_id: Some(rule.definition().id().to_owned()),
                path: Some(unit.path().to_owned()),
                reason: "the rule could not run".to_owned(),
            });
        }
    }
}

/// Records the matches that the unit's own declarations do not hide, as findings of the rule.
fn report(
    definition: &RuleDefinition,
    unit: &SourceUnit,
    root: &SyntaxNode,
    matches: &[RuleMatch],
    frontend: &super::frontend::FrontendSupport,
    collector: &mut RuleRunCollector,
) {
    if matches.is_empty() {
        return;
    }
    let declared = frontend.suppression().read(unit, root);
    for found in matches {
        let hidden = found
            .span
            .as_ref()
            .is_some_and(|span| declared.hides(definition.id(), span));
        if !hidden && let Some(finding) = finding_of(definition, unit, found) {
            collector.finding(finding);
        }
    }
}

fn finding_of(
    definition: &RuleDefinition,
    unit: &SourceUnit,
    found: &RuleMatch,
) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: definition.id().to_owned(),
        severity: definition.severity(),
        message: found.message.clone(),
    };
    let position = found
        .span
        .as_ref()
        .map(|span| (span.start_line(), span.start_column()));
    AnalysisFinding::new(detail, Some(unit.path().to_owned()), position)
        .ok()
        .map(|finding| {
            finding.with_flow(
                found.path.clone(),
                found.confidence,
                found.assumptions.clone(),
            )
        })
}
