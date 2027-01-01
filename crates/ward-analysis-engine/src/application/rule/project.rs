//! Whole-project rules: one run over the trees of every file of the rule's languages, or over a
//! summary of each file for a check that reads summaries.
use super::cache;
use super::collector::RuleRunCollector;
use super::prepared::{PreparedRule, Support, prepare_all};
use crate::domain::rule::{CompiledRule, FileSummaries, ProjectFiles, ProjectMatch, RuleDefinition, RuleMatcher};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, Certainty, FindingDetail, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, WorkLimit};

/// The files a project run reads and what reads them.
pub(super) struct Sources<'a> {
    pub units: &'a [SourceUnit],
    pub support: &'a Support,
    pub limit: &'a WorkLimit,
    /// The cache and the engine version that keep the summaries of each file; none without a cache.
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
    // only the checks of the project run here, so no other rule is held
    let prepared = prepare_all(rules, &[], support, matcher, &mut collector);
    let checks: Vec<(&PreparedRule, BTreeSet<AnalysisLanguage>)> = prepared
        .iter()
        .filter(|item| item.rule.as_ref().is_some_and(|rule| rule.is_project() && !covered_by_another(rule.definition(), &prepared, support)))
        .map(|item| (item, item.rule.as_ref().map_or_else(BTreeSet::new, |rule| reads(item, rule.definition(), support))))
        .collect();
    // The checks that read the same languages read the same trees and summaries, so the files are
    // parsed once for all of them, one set of languages at a time to keep one set in memory.
    let mut parsing: Groups = BTreeMap::new();
    let mut summarizing: Groups = BTreeMap::new();
    for (index, (item, reads)) in checks.iter().enumerate() {
        let Some(rule) = item.rule.as_deref() else { continue };
        let group = if rule.summaries().is_some() { &mut summarizing } else { &mut parsing };
        group.entry(reads).or_default().push((index, rule));
    }
    let mut found: Vec<Vec<AnalysisFinding>> = vec![Vec::new(); checks.len()];
    for (reads, members) in summarizing {
        for (index, matches) in sources.joined(reads, &members, files) {
            found[index] = matches;
        }
    }
    for (reads, members) in parsing {
        let trees = sources.parsed_trees(reads);
        for (index, rule) in members {
            found[index] = findings(rule.definition(), &rule.project_with_files(&trees, files));
        }
    }
    found.concat()
}

/// The checks of each set of languages, each with its place among all the checks.
type Groups<'a> = BTreeMap<&'a BTreeSet<AnalysisLanguage>, Vec<(usize, &'a dyn CompiledRule)>>;

/// The distinct summaries that the checks of one group read, by identity: each with the check that
/// writes it.
struct Summaries<'a> {
    identities: Vec<String>,
    writers: Vec<&'a dyn FileSummaries>,
    /// For each check of the group its place, its rule and the summary it reads.
    readers: Vec<(usize, &'a dyn CompiledRule, &'a dyn FileSummaries, usize)>,
}

impl<'a> Summaries<'a> {
    fn of(members: &[(usize, &'a dyn CompiledRule)]) -> Self {
        let checks: Vec<(usize, &'a dyn CompiledRule, &'a dyn FileSummaries, String)> = members
            .iter()
            .filter_map(|&(index, rule)| {
                let check = rule.summaries()?;
                Some((index, rule, check, cache::summary_identity(check.shared_as(), rule.definition())))
            })
            .collect();
        let writers: BTreeMap<&str, &'a dyn FileSummaries> = checks.iter().map(|(_, _, check, identity)| (identity.as_str(), *check)).collect();
        let identities: Vec<String> = writers.keys().map(|identity| (*identity).to_owned()).collect();
        let readers = checks
            .iter()
            .filter_map(|(index, rule, check, identity)| Some((*index, *rule, *check, identities.binary_search(identity).ok()?)))
            .collect();
        Self { writers: writers.into_values().collect(), identities, readers }
    }

    /// The summaries of a stored entry, when it holds every one in a form its check reads.
    fn stored(&self, entry: &str) -> Option<Vec<String>> {
        let stored = cache::decode_summaries(entry)?;
        let readable = stored.len() == self.writers.len() && stored.iter().zip(&self.writers).all(|(summary, check)| check.is_readable(summary));
        readable.then(|| stored.into_iter().map(str::to_owned).collect())
    }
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

    /// The findings of each check of `members`, with its place, over the summaries of the files of
    /// `reads`. A file that does not parse is left out. Each summary is held once, and all of them
    /// are dropped with the group.
    fn joined(&self, reads: &BTreeSet<AnalysisLanguage>, members: &[(usize, &dyn CompiledRule)], files: &ProjectFiles) -> Vec<(usize, Vec<AnalysisFinding>)> {
        let summaries = Summaries::of(members);
        let read = self.of(reads);
        let built = self.limit.map(&read, |unit| self.summaries_of(&summaries, unit));
        let cached = built.iter().flatten().filter(|(_, hit)| *hit).count();
        let mut by_path: Vec<BTreeMap<String, String>> = summaries.writers.iter().map(|_| BTreeMap::new()).collect();
        for (unit, built) in read.iter().zip(built) {
            for (map, summary) in by_path.iter_mut().zip(built.map(|(summaries, _)| summaries).into_iter().flatten()) {
                map.insert(unit.path().to_owned(), summary);
            }
        }
        summaries
            .readers
            .iter()
            .map(|&(index, rule, check, slot)| {
                log::debug!("event=project-summaries rule={} files={} parsed={} cached={cached}", rule.definition().id(), read.len(), read.len() - cached);
                (index, certain_findings(rule.definition(), &check.join_certain(&by_path[slot], files)))
            })
            .collect()
    }

    /// The summaries of `unit` and whether the store supplied them: the stored ones, else those of
    /// its tree, which are stored and the tree dropped, so a worker holds one tree at a time.
    fn summaries_of(&self, summaries: &Summaries, unit: &SourceUnit) -> Option<(Vec<String>, bool)> {
        let entry = self.store.map(|(cache, release)| (cache, cache::summary_key(release, &summaries.identities, unit)));
        if let Some(stored) = entry.as_ref().and_then(|(cache, key)| summaries.stored(&cache.read(key)?)) {
            return Some((stored, true));
        }
        let tree = self.tree(unit)?;
        let built: Vec<String> = summaries.writers.iter().map(|check| check.summarize(&tree)).collect();
        if let Some((cache, key)) = &entry {
            cache.write(key, &cache::encode_summaries(&built));
        }
        Some((built, false))
    }
}

fn findings(definition: &RuleDefinition, found: &[ProjectMatch]) -> Vec<AnalysisFinding> {
    found.iter().filter_map(|m| finding(definition, m)).collect()
}

fn certain_findings(definition: &RuleDefinition, found: &[(ProjectMatch, Certainty)]) -> Vec<AnalysisFinding> {
    found.iter().filter_map(|(m, certainty)| finding(definition, m).map(|f| f.with_certainty(*certainty))).collect()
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
