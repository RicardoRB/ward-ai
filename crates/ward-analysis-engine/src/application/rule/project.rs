//! Whole-project rules: one run over the trees of every file of the rule's languages.
use super::collector::RuleRunCollector;
use super::prepared::{PreparedRule, Support, prepare_all};
use crate::domain::rule::{ProjectFiles, ProjectMatch, RuleDefinition, RuleMatcher};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, FindingDetail, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::WorkLimit;

pub(super) fn run_project(
    matcher: &dyn RuleMatcher,
    units: &[SourceUnit],
    support: &Support,
    rules: &[RuleDefinition],
    files: &ProjectFiles,
    limit: &WorkLimit,
) -> Vec<AnalysisFinding> {
    let mut collector = RuleRunCollector::default();
    let prepared = prepare_all(rules, support, matcher, &mut collector);
    let checks: Vec<(&PreparedRule, BTreeSet<AnalysisLanguage>)> = prepared
        .iter()
        .filter(|item| item.rule.as_ref().is_some_and(|rule| rule.is_project() && !covered_by_another(rule.definition(), &prepared, support)))
        .map(|item| (item, item.rule.as_ref().map_or_else(BTreeSet::new, |rule| reads(item, rule.definition(), support))))
        .collect();
    // The checks that read the same languages read the same trees, so the files are parsed once for all of them,
    // one set of languages at a time to keep one set of trees in memory.
    let mut groups: BTreeMap<&BTreeSet<AnalysisLanguage>, Vec<usize>> = BTreeMap::new();
    for (index, (_, reads)) in checks.iter().enumerate() {
        groups.entry(reads).or_default().push(index);
    }
    let mut found: Vec<Vec<AnalysisFinding>> = vec![Vec::new(); checks.len()];
    for (reads, members) in groups {
        let trees = parsed_trees(reads, units, support, limit);
        for index in members {
            let Some(rule) = checks[index].0.rule.as_ref() else { continue };
            found[index] = rule.project_with_files(&trees, files).iter().filter_map(|m| finding(rule.definition(), m)).collect();
        }
    }
    found.concat()
}

/// The languages a project check reads: those its rule runs on, and the project languages the
/// frontend of each declares, where that language's frontend provides the rule's capability.
fn reads(item: &PreparedRule, definition: &RuleDefinition, support: &Support) -> BTreeSet<AnalysisLanguage> {
    let mut reads: BTreeSet<AnalysisLanguage> = item.runnable.iter().copied().collect();
    let extras = definition
        .languages()
        .iter()
        .filter_map(|language| support.get(language))
        .flat_map(|frontend| frontend.project_languages().iter().copied());
    reads.extend(extras.filter(|extra| support.get(extra).is_some_and(|f| f.provides(definition.capability()))));
    reads
}

/// Whether another project check of the same name reads the files this one reads, so this one
/// would report them twice: a TypeScript check reads its JavaScript files.
fn covered_by_another(definition: &RuleDefinition, prepared: &[PreparedRule], support: &Support) -> bool {
    prepared
        .iter()
        .filter_map(|item| item.rule.as_ref())
        .filter(|rule| rule.is_project())
        .map(|rule| rule.definition())
        .filter(|other| other.id() != definition.id() && check_name(other) == check_name(definition))
        .any(|other| {
            other.languages().iter().any(|language| {
                support.get(language).is_some_and(|frontend| {
                    definition.languages().iter().all(|read| frontend.project_languages().contains(read))
                })
            })
        })
}

/// The name of a rule after its language, such as `knip-unresolved`.
fn check_name(definition: &RuleDefinition) -> &str {
    definition.id().split_once('/').map_or(definition.id(), |(_, name)| name)
}

/// The trees of the files of `reads` that parse, parsed as many at a time as `limit` allows. A file
/// that does not parse, or whose frontend gives no tree, is left out.
fn parsed_trees(
    reads: &BTreeSet<AnalysisLanguage>,
    units: &[SourceUnit],
    support: &Support,
    limit: &WorkLimit,
) -> BTreeMap<String, SyntaxNode> {
    let read: Vec<&SourceUnit> = units.iter().filter(|unit| reads.contains(&unit.language())).collect();
    limit
        .map(&read, |unit| {
            let result = support.get(&unit.language())?.parse(unit)?;
            result.diagnostics.is_empty().then(|| (unit.path().to_owned(), result.tree))
        })
        .into_iter()
        .flatten()
        .collect()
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
