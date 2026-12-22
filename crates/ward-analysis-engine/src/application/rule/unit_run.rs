//! Runs the prepared rules over one unit.
use super::collector::RuleRunCollector;
use super::prepared::{PreparedRule, Support};
use super::related::Related;
use super::trees::UnitTree;
use crate::domain::check::{FlowView, ScopeView, UnitViews, visits};
use crate::domain::rule::{
    CompiledRule, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatch,
};
use ward_analysis_api::domain::ir::{AnalysisFinding, FindingDetail, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::AnalysisFailed;
use ward_analysis_api::domain::port::{FilePhase, FileWork, time};

/// Runs every rule that covers `unit`, in rule order, over one tree and one collector.
pub(super) fn analyze_unit(
    unit: &SourceUnit,
    support: &Support,
    prepared: &[PreparedRule],
    file_work: &dyn FileWork,
    related: &Related,
) -> RuleRunCollector {
    let mut collector = RuleRunCollector::default();
    let mut tree = UnitTree::default();
    let mut views: Option<UnitViews> = None;
    let Some(frontend) = support.get(&unit.language()) else {
        return collector;
    };
    for rule in prepared
        .iter()
        .filter(|p| p.runnable.contains(&unit.language()))
    {
        let Some(compiled) = &rule.rule else { continue };
        let id = compiled.definition().id();
        if !tree.is_parsed() {
            time(file_work, unit.path(), FilePhase::Parse, "parse", || {
                tree.get(unit, frontend, &mut collector);
            });
        }
        time(file_work, unit.path(), FilePhase::Analysis, id, || {
            if let Some(root) = tree.get(unit, frontend, &mut collector) {
                let wants = reads_views(compiled.definition().capability());
                let none = UnitViews::default();
                let seen = if wants {
                    views.get_or_insert_with(|| views_of(unit, root, frontend, related))
                } else {
                    &none
                };
                run_rule(
                    compiled.as_ref(),
                    unit,
                    root,
                    frontend,
                    seen,
                    &mut collector,
                );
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
    views: &UnitViews,
    collector: &mut RuleRunCollector,
) {
    match matches_of(rule, unit, root, frontend, views) {
        Ok(matches) => report(rule, unit, root, &matches, frontend, collector),
        Err(_) => {
            log::trace!("event=rule-failed rule={}", rule.definition().id());
            collector.record_error(RuleExecutionError {
                rule_id: Some(rule.definition().id().to_owned()),
                path: Some(unit.path().to_owned()),
                reason: "the rule could not run".to_owned(),
            });
        }
    }
}

/// The matches of `rule`, asking the type facts first when the rule reads them.
fn matches_of(
    rule: &dyn CompiledRule,
    unit: &SourceUnit,
    root: &SyntaxNode,
    frontend: &super::frontend::FrontendSupport,
    views: &UnitViews,
) -> Result<Vec<RuleMatch>, AnalysisFailed> {
    let need = rule.needs();
    if need.is_none() {
        return rule.matches_viewed(root, unit, views);
    }
    // A rule that reads types still runs when the frontend has none: every fact is unknown, so it reports nothing.
    let known = frontend.type_facts().map_or_else(Default::default, |facts| {
        let spans: Vec<Span> = visits(root, &|kind| need.node_kinds.contains(kind))
            .iter()
            .map(|visit| visit.node.span)
            .collect();
        (*facts.facts_of(unit, &spans, &need.facts)).clone().with_project(facts.project_properties(unit))
    });
    // A place whose type is unknown gives no finding: partial type facts stay silent.
    rule.matches_typed_viewed(root, unit, &known, views)
}

/// Records the matches that the unit's own declarations do not hide, as findings of the rule.
fn report(
    rule: &dyn CompiledRule,
    unit: &SourceUnit,
    root: &SyntaxNode,
    matches: &[RuleMatch],
    frontend: &super::frontend::FrontendSupport,
    collector: &mut RuleRunCollector,
) {
    if matches.is_empty() {
        return;
    }
    let definition = rule.definition();
    let declared = frontend.suppression().read(unit, root);
    for found in matches {
        let hidden = found
            .span
            .as_ref()
            .is_some_and(|span| declared.hides(definition.id(), span));
        let test_code = found.span.as_ref().is_some_and(|span| declared.is_test_code(span));
        if test_code && rule.skips_test_code() {
            log::debug!("event=match_skipped_in_test_code rule={} file={}", definition.id(), unit.path());
            continue;
        }
        if !hidden && let Some(finding) = finding_of(definition, unit, found) {
            collector.finding(finding.with_test_code(test_code));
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
            .with_certainty(found.certainty)
            .with_target_needed(found.target_needed)
        })
}

/// Whether a rule of `capability` is given the views of a unit: a check of types may read the
/// scopes too.
fn reads_views(capability: RuleCapability) -> bool {
    matches!(
        capability,
        RuleCapability::Scopes | RuleCapability::Cfg | RuleCapability::Dataflow | RuleCapability::Taint | RuleCapability::Types
    )
}

/// The scopes and graphs of `unit` that its frontend provides, built once for all rules.
fn views_of(
    unit: &SourceUnit,
    root: &SyntaxNode,
    frontend: &super::frontend::FrontendSupport,
    related: &Related,
) -> UnitViews {
    UnitViews {
        scopes: frontend
            .scopes()
            .map(|analysis| ScopeView::new(analysis.analyze(unit, root), analysis.clone())),
        flow: frontend.flow().map(|lowering| {
            let graphs = lowering.lower(unit, root).graphs;
            let (around, taint) = related.of(unit.path(), &graphs);
            FlowView {
                related: around,
                graphs,
                files: related.files_of(unit.path()),
                taint: std::sync::Arc::new(taint),
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_that_read_scopes_or_graphs_get_the_views() {
        for capability in [RuleCapability::Scopes, RuleCapability::Cfg, RuleCapability::Dataflow, RuleCapability::Taint, RuleCapability::Types] {
            assert!(reads_views(capability), "{capability:?}");
        }
        assert!(!reads_views(RuleCapability::Syntax));
    }
}
