//! Whole-project rules: one run over the trees of every file of the rule's languages, or over a
//! summary of each file for a check that reads summaries.
use super::cache;
use super::collector::RuleRunCollector;
use super::prepared::{PreparedRule, Support, prepare_all};
use crate::domain::rule::{FileSummaries, ProjectFiles, ProjectMatch, RuleDefinition, RuleMatcher};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, FindingDetail, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, WorkLimit};

/// The files a project run reads and what reads them.
pub(super) struct Sources<'a> {
    pub units: &'a [SourceUnit],
    pub support: &'a Support,
    pub limit: &'a WorkLimit,
    /// The cache and the engine version that keep the summary of each file; none without a cache.
    pub store: Option<(&'a dyn AnalysisCache, &'a str)>,
}

pub(super) fn run_project(
    matcher: &dyn RuleMatcher,
    sources: &Sources,
    rules: &[RuleDefinition],
    files: &ProjectFiles,
) -> Vec<AnalysisFinding> {
    let support = sources.support;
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
    let mut found: Vec<Vec<AnalysisFinding>> = vec![Vec::new(); checks.len()];
    for (index, (item, reads)) in checks.iter().enumerate() {
        let Some(rule) = item.rule.as_deref() else { continue };
        match rule.summaries() {
            Some(summaries) => found[index] = findings(rule.definition(), &sources.joined(summaries, rule.definition(), reads)),
            None => groups.entry(reads).or_default().push(index),
        }
    }
    for (reads, members) in groups {
        let trees = sources.parsed_trees(reads);
        for index in members {
            let Some(rule) = checks[index].0.rule.as_deref() else { continue };
            found[index] = findings(rule.definition(), &rule.project_with_files(&trees, files));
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

impl Sources<'_> {
    /// The units written in one of `reads`.
    fn of(&self, reads: &BTreeSet<AnalysisLanguage>) -> Vec<&SourceUnit> {
        self.units.iter().filter(|unit| reads.contains(&unit.language())).collect()
    }

    /// The tree of `unit`; none when it does not parse or its frontend gives no tree.
    fn tree(&self, unit: &SourceUnit) -> Option<SyntaxNode> {
        let result = self.support.get(&unit.language())?.parse(unit)?;
        result.diagnostics.is_empty().then_some(result.tree)
    }

    /// The trees of the files of `reads` that parse, parsed as many at a time as the limit allows.
    fn parsed_trees(&self, reads: &BTreeSet<AnalysisLanguage>) -> BTreeMap<String, SyntaxNode> {
        self.limit
            .map(&self.of(reads), |unit| Some((unit.path().to_owned(), self.tree(unit)?)))
            .into_iter()
            .flatten()
            .collect()
    }

    /// The matches of `check`, the check of `rule`, over the summary of each file of `reads`. A
    /// file that does not parse is left out.
    fn joined(&self, check: &dyn FileSummaries, rule: &RuleDefinition, reads: &BTreeSet<AnalysisLanguage>) -> Vec<ProjectMatch> {
        let read = self.of(reads);
        let summaries = self.limit.map(&read, |unit| self.summary(check, rule, unit));
        let cached = summaries.iter().flatten().filter(|(_, hit)| *hit).count();
        log::debug!("event=project-summaries rule={} files={} parsed={} cached={cached}", rule.id(), read.len(), read.len() - cached);
        let by_path = read.iter().zip(summaries).filter_map(|(unit, summary)| Some((unit.path().to_owned(), summary?.0))).collect();
        check.join(&by_path)
    }

    /// The summary of `unit` and whether the store supplied it: the stored one, else the one of its
    /// tree, which is stored and the tree dropped, so a worker holds one tree at a time.
    fn summary(&self, check: &dyn FileSummaries, rule: &RuleDefinition, unit: &SourceUnit) -> Option<(String, bool)> {
        let entry = self.store.map(|(cache, release)| (cache, cache::summary_key(release, rule, unit)));
        let stored = entry.as_ref().and_then(|(cache, key)| cache.read(key));
        let stored = stored.as_deref().and_then(cache::decode_summary).filter(|summary| check.is_readable(summary));
        if let Some(summary) = stored {
            return Some((summary.to_owned(), true));
        }
        let summary = check.summarize(&self.tree(unit)?);
        if let Some((cache, key)) = &entry {
            cache.write(key, &cache::encode_summary(&summary));
        }
        Some((summary, false))
    }
}

fn findings(definition: &RuleDefinition, found: &[ProjectMatch]) -> Vec<AnalysisFinding> {
    found.iter().filter_map(|m| finding(definition, m)).collect()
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
