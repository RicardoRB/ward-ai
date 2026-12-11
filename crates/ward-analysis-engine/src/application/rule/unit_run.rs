//! Runs the prepared rules over one unit.
use super::collector::RuleRunCollector;
use super::prepared::{PreparedRule, Support};
use super::related::Related;
use super::trees::UnitTree;
use crate::domain::check::{FlowView, ScopeView, UnitViews, visits};
use crate::domain::rule::{
    CompiledRule, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatch,
};
use ward_analysis_api::domain::ir::{AnalysisFinding, Certainty, FindingDetail, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::AnalysisFailed;
use ward_analysis_api::domain::port::{FilePhase, FileWork, time};
use ward_analysis_api::domain::types::UnitTypeFacts;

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
                let wants = matches!(
                    compiled.definition().capability(),
                    RuleCapability::Scopes
                        | RuleCapability::Cfg
                        | RuleCapability::Dataflow
                        | RuleCapability::Taint
                );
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
        Ok(matches) => report(rule.definition(), unit, root, &matches, frontend, collector),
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
    // A rule that reads types still runs when the frontend has none: every fact is unknown.
    let known = frontend.type_facts().map_or_else(Default::default, |facts| {
        let spans: Vec<Span> = visits(root, &|kind| need.node_kinds.contains(kind))
            .iter()
            .map(|visit| visit.node.span)
            .collect();
        facts.facts_of(unit, &spans, &need.facts)
    });
    // Only a unit with no fact at all is recorded: a resolver that answered some spans may leave
    // others out for a type it cannot name, and the rule stays silent there, as before.
    let facts = if known.is_empty() { std::sync::Arc::new(known.recording()) } else { known };
    let mut matches = rule.matches_typed(root, unit, &facts)?;
    matches.extend(unresolved_matches(rule, &matches, &facts));
    Ok(matches)
}

/// The places a rule asked a type fact about and found it unknown, as `low` matches: it could not
/// decide there, and silence would hide what it might have found (#1030). A place the rule reports
/// anyway is left out.
fn unresolved_matches(rule: &dyn CompiledRule, found: &[RuleMatch], facts: &UnitTypeFacts) -> Vec<RuleMatch> {
    let message = rule.unresolved_message();
    facts
        .unknown_spans()
        .into_iter()
        .filter(|span| !found.iter().any(|reported| reported.span.as_ref() == Some(span)))
        .map(|span| RuleMatch::at(span, message.clone()).with_certainty(Certainty::Low))
        .collect()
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
            .with_certainty(found.certainty)
        })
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
