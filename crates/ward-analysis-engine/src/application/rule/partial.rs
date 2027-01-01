//! The check after an edit: the run of the edited units alone, over the same keys as a full run.
use super::release::release;
use super::bits::Bits;
use super::cache::{self, CachedRun};
use super::collector::RuleRunCollector;
use super::duplicates::is_duplicate_rule;
use super::engine::{RuleEngine, UnitRun, by_language, facts_digest};
use super::file_entry::{Entries, Store};
use super::prepared::{PreparedRule, Support, is_served, prepare_all};
use super::related::Related;
use super::stages::StageInputs;
use super::symbols::is_chosen;
use super::trees::unparsed_error;
use crate::domain::rule::{RuleCapability, RuleDefinition, RuleExecutionError};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::phase;

impl RuleEngine {
    /// The part of [`Self::run_cached`] over the units at the `edited` paths: their findings, errors
    /// and rules not run, each under the key a full run uses, so the next full run reads them. The
    /// other files are read from their stored entries. Only the rules of the languages of the edited
    /// units are prepared, and the entry of the whole run is neither read nor written. A path without
    /// a unit, such as a deleted file, has nothing to analyse. A file that was not edited and that
    /// its frontend cannot parse fails this run too; a rule that fails on such a file waits for the
    /// full run.
    #[must_use]
    pub fn run_edited(&self, inputs: &StageInputs, rules: &[RuleDefinition], edited: &[String]) -> CachedRun {
        let paths: BTreeSet<&str> = edited.iter().map(String::as_str).collect();
        let targets: Vec<&SourceUnit> = inputs.units.iter().filter(|unit| paths.contains(unit.path())).collect();
        let support = by_language(inputs.frontends);
        let mut collector = RuleRunCollector::default();
        let own = rules_of(rules, &targets);
        let prepared = phase(self.file_work().as_ref(), "prepare rules", || prepare_all(&own, inputs.units, &support, self.matcher(), &mut collector));
        let (outcomes, related) = self.target_outcomes(inputs, rules, &targets, (&support, &prepared));
        let others: Vec<&SourceUnit> = inputs.units.iter().filter(|unit| !paths.contains(unit.path())).collect();
        self.unparsed(inputs, rules, &others, (&support, &related)).into_iter().for_each(|error| collector.record_error(error));
        let cached = outcomes.iter().filter(|(_, hit)| *hit).count();
        let analyzed = outcomes.len() - cached;
        log::debug!("event=edited-run units={} analyzed={analyzed} cached={cached}", targets.len());
        outcomes.into_iter().for_each(|(run, _)| collector.add_all(run));
        let read: Vec<String> = targets.iter().map(|unit| unit.path().to_owned()).filter(|path| related.unparsed.contains(path)).collect();
        collector.unread(&read);
        let waiting = prepared_waiting(&own, &prepared);
        let result = collector.result();
        release((related, prepared));
        CachedRun { result, analyzed, cached, waiting }
    }

    /// The ids of the rules of `rules` that [`Self::run_edited`] leaves to the full check, since they
    /// run only over the whole project: the duplicate-code rules, the rules of the project (project
    /// checks) and those over the summaries of its files (unused definitions, cycles, architecture).
    #[must_use]
    pub fn waiting_rules(&self, rules: &[RuleDefinition]) -> BTreeSet<String> {
        let waits = |rule: &&RuleDefinition| runs_over_the_project(rule) || self.matcher().compile(rule).is_ok_and(|compiled| compiled.is_project());
        rules.iter().filter(waits).map(|rule| rule.id().to_owned()).collect()
    }

    /// The outcome of each of `targets` and the other files as their keys read them; the keys are
    /// made with all of `rules`, as a full run makes them.
    fn target_outcomes(&self, inputs: &StageInputs, rules: &[RuleDefinition], targets: &[&SourceUnit], prepared: (&Support, &[PreparedRule])) -> (Vec<(RuleRunCollector, bool)>, Related) {
        if targets.is_empty() {
            return (Vec::new(), Related::default());
        }
        let (support, prepared) = prepared;
        let rules_key = cache::rules_digest(rules);
        let digests: BTreeMap<&str, String> = targets.iter().map(|unit| (unit.path(), facts_digest(unit, support, rules))).collect();
        let run = UnitRun::of_targets(inputs, targets, rules, support, prepared);
        let analysed = self.analysed_run(&run, store(inputs), &rules_key, &digests);
        (analysed.outcomes, analysed.related)
    }

    /// The errors of the files of `others` that their frontend cannot parse, in each language that a
    /// rule of `rules` runs on, as a full run reports them. A file that `related` read is not read
    /// again, and any other is read from its stored entry when it has one.
    fn unparsed(&self, inputs: &StageInputs, rules: &[RuleDefinition], others: &[&SourceUnit], read: (&Support, &Related)) -> Vec<RuleExecutionError> {
        let (support, related) = read;
        let ran: BTreeSet<AnalysisLanguage> = rules.iter().filter(|rule| is_served(rule, support)).flat_map(|rule| rule.languages().iter().copied()).collect();
        let ran: Vec<&SourceUnit> = others.iter().copied().filter(|unit| ran.contains(&unit.language())).collect();
        let entries = Entries::new(inputs.frontends, self.dependencies(), Some(store(inputs)));
        let panics = self.limit().map(&ran, |unit| {
            if related.ids.contains_key(unit.path()) && related.read_languages.contains(&unit.language()) && entries.reads(unit.language()) {
                related.unparsed.iter().any(|path| path == unit.path())
            } else {
                entries.panics(unit)
            }
        });
        ran.iter().zip(panics).filter(|(_, panics)| *panics).map(|(unit, _)| unparsed_error(unit.path())).collect()
    }
}

// The files the keys of some units read.
impl Related {
    /// The files at `paths` and those they depend on: all that the keys of their units read.
    pub(super) fn read_by<'p>(&self, paths: impl Iterator<Item = &'p str>) -> Vec<u32> {
        let mut read = Bits::new(self.names.len());
        for id in paths.filter_map(|path| self.ids.get(path)) {
            read.insert(*id);
            read.union(&self.closure[*id as usize]);
        }
        read.ids()
    }
}

fn store<'a>(inputs: &StageInputs<'a>) -> Store<'a> {
    Store { cache: inputs.cache, release: inputs.release }
}

/// Whether a stage over the whole project runs `rule`, whatever its compiled check says.
fn runs_over_the_project(rule: &RuleDefinition) -> bool {
    is_duplicate_rule(rule) || is_chosen(rule)
}

/// What [`RuleEngine::waiting_rules`] gives for `rules`, read from their `prepared` form, in the
/// same order, without compiling them again.
fn prepared_waiting(rules: &[RuleDefinition], prepared: &[PreparedRule]) -> BTreeSet<String> {
    let prepared = rules.iter().filter(|rule| rule.capability() != RuleCapability::Text).zip(prepared);
    let waits = |(rule, prepared): &(&RuleDefinition, &PreparedRule)| runs_over_the_project(rule) || prepared.rule.as_ref().is_some_and(|compiled| compiled.is_project());
    prepared.filter(waits).map(|(rule, _)| rule.id().to_owned()).collect()
}

/// The rules that cover a language of one of `units`.
fn rules_of(rules: &[RuleDefinition], units: &[&SourceUnit]) -> Vec<RuleDefinition> {
    let languages: BTreeSet<AnalysisLanguage> = units.iter().map(|unit| unit.language()).collect();
    rules.iter().filter(|rule| languages.iter().any(|language| rule.languages().contains(language))).cloned().collect()
}

#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod panic_tests;
#[cfg(test)]
mod tests;
