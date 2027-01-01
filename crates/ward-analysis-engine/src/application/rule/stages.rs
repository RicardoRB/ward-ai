//! The whole-project stages of the gate through the result cache. Each stage runs once for each
//! group of rules that read the same languages, over the units of those languages only, so an edit
//! to a file of one language reads the cached results of the groups that do not read it.
use super::collector::RuleRunCollector;
use super::engine::RuleEngine;
use super::file_entry::Store;
use super::frontend::FrontendSupport;
use super::symbols::{self, summary_cache};
use super::trees::unparsed_error;
use crate::domain::rule::{ProjectFiles, RuleDefinition, RuleExecutionError};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, DependencySupport};

/// What every cached stage reads: the units and frontends, the cache and the digest of the rest.
pub struct StageInputs<'a> {
    /// Where the outcomes of the stages are kept.
    pub cache: &'a dyn AnalysisCache,
    /// The engine version joined with the project digests of the languages.
    pub version: &'a str,
    /// The engine version alone, since an edit to another file can change `version`. What depends
    /// only on one file, such as a project check's summary of its path and text, is kept under it.
    /// So are the stored entries of the files and the keys of the units, each with what the project adds
    /// for its own language.
    pub release: &'a str,
    /// A digest of what the stages read besides the units: manifests, project files, build layout.
    pub extra: &'a str,
    /// Every unit of the run.
    pub units: &'a [SourceUnit],
    /// The frontend of each language.
    pub frontends: &'a [FrontendSupport],
}

type Languages = BTreeSet<AnalysisLanguage>;
type Outcome = (Vec<AnalysisFinding>, Vec<RuleExecutionError>);

/// The rules, each group with the languages whose units it reads.
type Groups = Vec<(Languages, Vec<RuleDefinition>)>;

impl RuleEngine {
    /// The findings of the whole-project rules among `rules`. Rules whose files overlap run
    /// together, so a check that another covers is still left out, and a group is read from the
    /// cache while no file of its languages changed.
    #[must_use]
    pub fn run_project_cached(&self, inputs: &StageInputs, rules: &[RuleDefinition], files: &ProjectFiles) -> Outcome {
        let reads = |rule: &RuleDefinition| project_reads(rule, inputs.frontends);
        let groups = merged(rules.iter().map(|rule| (reads(rule), rule.clone())).collect());
        together(groups.into_iter().map(|(languages, own)| self.group(inputs, "project", &languages, &own, || (self.project_rules(&of(inputs.units, &languages), inputs.frontends, &own, files, Some((inputs.cache, inputs.release))), Vec::new()))))
    }

    /// The findings and architecture errors of the symbols rules among `rules`. They read the
    /// summaries of every unit of every language, as a run without the cache does (an
    /// unused-definition rule counts a name spelled in any file), so one entry holds them all and
    /// an edit to any unit runs the join again; each file's summary is in its stored entry, so
    /// that run summarizes only the edited files.
    #[must_use]
    pub fn run_symbols_cached(&self, inputs: &StageInputs, dependencies: &[DependencySupport], rules: &[RuleDefinition], files: &BTreeMap<String, String>) -> Outcome {
        let own: Vec<RuleDefinition> = rules.iter().filter(|rule| symbols::is_chosen(rule)).cloned().collect();
        if own.is_empty() {
            return Outcome::default();
        }
        let everything: Languages = inputs.units.iter().map(SourceUnit::language).collect();
        self.group(inputs, "symbols", &everything, &own, || {
            // A miss summarizes only the files whose content changed; the join below is the rest.
            let (summaries, _) = summary_cache::summaries(Store { cache: inputs.cache, release: inputs.release }, inputs.units, inputs.frontends, dependencies, self.limit());
            symbols::run_over(inputs.units, dependencies, &own, files, &summaries)
        })
    }

    /// The findings of the duplicate-code rules among `rules`; each language is compared and cached
    /// on its own.
    #[must_use]
    pub fn run_duplicates_cached(&self, inputs: &StageInputs, rules: &[RuleDefinition]) -> Outcome {
        let mut groups: BTreeMap<Languages, Vec<RuleDefinition>> = BTreeMap::new();
        for rule in rules.iter().filter(|rule| super::duplicates::is_duplicate_rule(rule)) {
            groups.entry(rule.languages().iter().take(1).copied().collect()).or_default().push(rule.clone());
        }
        // A miss parses only the files that have no stored tokens.
        let store = Store { cache: inputs.cache, release: inputs.release };
        let found = |languages: &Languages, own: &[RuleDefinition]| super::duplicates::run(own, &of(inputs.units, languages), inputs.frontends, self.limit(), Some(store));
        together(groups.into_iter().map(|(languages, own)| self.group(inputs, "duplicates", &languages, &own, || (found(&languages, &own), Vec::new()))))
    }

    fn group(&self, inputs: &StageInputs, stage: &str, languages: &Languages, rules: &[RuleDefinition], work: impl FnOnce() -> Outcome) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>) {
        let name = format!("{stage}:{languages:?}");
        // A file that a frontend panics on is left out of what the stage gives: that is an error
        // of the run, and what the stage gave is not kept.
        let stage = || {
            let seen: Vec<usize> = inputs.frontends.iter().map(FrontendSupport::panics).collect();
            let (findings, mut errors) = work();
            let new: BTreeSet<String> = inputs.frontends.iter().zip(seen).flat_map(|(frontend, seen)| frontend.panicked_since(seen)).collect();
            errors.extend(new.iter().map(|path| unparsed_error(path)));
            RuleRunCollector { findings, errors, panicked: !new.is_empty(), ..RuleRunCollector::default() }
        };
        let (findings, errors, _) = self.kept_stage(inputs.cache, (inputs.version, &name), (&[rules], &of(inputs.units, languages), inputs.extra), stage);
        (findings, errors)
    }
}

/// The findings and errors of the groups of a stage, in order.
fn together(groups: impl Iterator<Item = Outcome>) -> Outcome {
    groups.fold(Outcome::default(), |mut all, (findings, errors)| {
        all.0.extend(findings);
        all.1.extend(errors);
        all
    })
}

/// The units written in one of `languages`.
fn of(units: &[SourceUnit], languages: &Languages) -> Vec<SourceUnit> {
    units.iter().filter(|unit| languages.contains(&unit.language())).cloned().collect()
}

/// The languages a project check reads: its own and those its frontends declare.
fn project_reads(rule: &RuleDefinition, frontends: &[FrontendSupport]) -> Languages {
    let mut reads: Languages = rule.languages().iter().copied().collect();
    let extra = frontends.iter().filter(|frontend| rule.covers(frontend.language())).flat_map(|frontend| frontend.project_languages().iter().copied());
    reads.extend(extra);
    reads
}

/// Joins the groups whose languages overlap, until none does.
fn merged(rules: Vec<(Languages, RuleDefinition)>) -> Groups {
    let mut groups: Groups = Vec::new();
    for (languages, rule) in rules {
        let (overlapping, mut rest): (Groups, Groups) = groups.into_iter().partition(|(own, _)| !own.is_disjoint(&languages));
        let mut joined = (languages, vec![rule]);
        for (own, rules) in overlapping {
            joined.0.extend(own);
            joined.1.extend(rules);
        }
        rest.push(joined);
        groups = rest;
    }
    groups
}
