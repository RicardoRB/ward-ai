//! Whole-project rules: one run over the trees of every file of the rule's languages.
use super::collector::RuleRunCollector;
use super::prepared::{Support, prepare_all};
use super::trees::UnitTree;
use crate::domain::rule::{ProjectFiles, ProjectMatch, RuleDefinition, RuleMatcher};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisFinding, FindingDetail, SourceUnit, SyntaxNode};

pub(super) fn run_project(
    matcher: &dyn RuleMatcher,
    units: &[SourceUnit],
    support: &Support,
    rules: &[RuleDefinition],
    files: &ProjectFiles,
) -> Vec<AnalysisFinding> {
    let mut collector = RuleRunCollector::default();
    let prepared = prepare_all(rules, support, matcher, &mut collector);
    let mut findings = Vec::new();
    for item in &prepared {
        let Some(rule) = item.rule.as_ref().filter(|rule| rule.is_project()) else {
            continue;
        };
        let trees = parsed_trees(rule.definition(), units, support, &mut collector);
        findings.extend(
            rule.project_with_files(&trees, files)
                .iter()
                .filter_map(|m| finding(rule.definition(), m)),
        );
    }
    findings
}

/// The trees of the files of the rule's languages that parse.
fn parsed_trees(
    definition: &RuleDefinition,
    units: &[SourceUnit],
    support: &Support,
    collector: &mut RuleRunCollector,
) -> BTreeMap<String, SyntaxNode> {
    let mut trees = BTreeMap::new();
    for unit in units
        .iter()
        .filter(|unit| definition.covers(unit.language()))
    {
        let Some(frontend) = support.get(&unit.language()) else {
            continue;
        };
        if let Some(root) = UnitTree::default().get(unit, frontend, collector) {
            trees.insert(unit.path().to_owned(), root.clone());
        }
    }
    trees
}

fn finding(definition: &RuleDefinition, found: &ProjectMatch) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: definition.id().to_owned(),
        severity: definition.severity(),
        message: found.message.clone(),
    };
    let position = found
        .span
        .as_ref()
        .map(|span| (span.start_line(), span.start_column()));
    AnalysisFinding::new(detail, Some(found.path.clone()), position).ok()
}
