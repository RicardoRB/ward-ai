//! The load of the type facts that a check after an edit starts before it reads what the other
//! files declare, so it goes beside all that follows, and the facts of the edited files that its
//! thread works out as soon as the load has ended.
use super::engine::{RuleEngine, by_language, typed_facts};
use super::frontend::FrontendSupport;
use crate::domain::rule::{RuleCapability, RuleDefinition};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::FactKind;

/// The stack of a thread that loads facts: that of the run's workers.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// The loads that a run is sure to need, not started yet.
pub struct EarlyLoads<'a>(Vec<Box<dyn FnOnce() + Send + 'a>>);

impl RuleEngine {
    /// The loads of the type facts that the `edited` files among `units` are sure to need, decided
    /// here (see [`TypeFacts::load_early`]): none for a file that no rule of `rules` reads types
    /// for, and none with one thread, where the facts load after the preparation. Each load goes on
    /// to work out the facts of its files that those rules read
    /// ([`TypeFacts::work_ahead`]), so they do not wait for the rules of the other files.
    #[must_use]
    pub fn early_loads<'a>(&'a self, (frontends, rules): (&[FrontendSupport], &'a [RuleDefinition]), units: &'a [SourceUnit], edited: &[String]) -> EarlyLoads<'a> {
        if self.limit().threads() <= 1 || edited.is_empty() {
            return EarlyLoads(Vec::new());
        }
        let targets: Vec<&SourceUnit> = units.iter().filter(|unit| edited.iter().any(|path| path == unit.path())).collect();
        let support = by_language(frontends);
        let load = |(language, _, own): (AnalysisLanguage, &dyn TypeFacts, Vec<&'a SourceUnit>)| {
            let facts = support.get(&language)?.shared_type_facts()?;
            let load = facts.load_early(&own)?;
            let then = move || {
                load();
                let kinds = self.kinds_read(rules, language);
                own.iter().for_each(|unit| answer_ahead(facts.as_ref(), unit, &kinds));
            };
            Some(Box::new(then) as Box<dyn FnOnce() + Send + 'a>)
        };
        EarlyLoads(typed_facts(&support, rules, &targets).into_iter().filter_map(load).collect())
    }

    /// Every kind of fact that the rules of `rules` for `language` read, as the rules of a file ask
    /// them. A rule that does not compile reads none; the preparation reports it.
    fn kinds_read(&self, rules: &[RuleDefinition], language: AnalysisLanguage) -> BTreeSet<FactKind> {
        let typed = rules.iter().filter(|rule| rule.capability() == RuleCapability::Types && rule.languages().contains(&language));
        typed.filter_map(|rule| self.matcher().compile(rule).ok()).flat_map(|rule| rule.needs().facts).collect()
    }
}

/// Works out the `kinds` of `unit` before the rules ask. A panic here fails nothing: the facts
/// keep no answer of it, so a run whose rules ask about the file works it out again and fails then,
/// and a file that no rule runs on, such as one that does not parse, does not fail it.
fn answer_ahead(facts: &dyn TypeFacts, unit: &SourceUnit, kinds: &BTreeSet<FactKind>) {
    if catch_unwind(AssertUnwindSafe(|| facts.work_ahead(unit, kinds))).is_err() {
        log::debug!("event=facts-ahead-failed path={}", unit.path());
    }
}

impl EarlyLoads<'_> {
    /// Runs `work` with the loads beside it, each on a thread of its own that takes no permit of
    /// the work limit, and gives what `work` gives once they have ended, so nothing they read is
    /// released under them. A load that panics fails the run as one on the calling thread would.
    /// A load whose thread cannot start is left to whatever asks for the facts first.
    pub fn beside<T>(self, work: impl FnOnce() -> T) -> T {
        std::thread::scope(|scope| {
            let thread = || std::thread::Builder::new().name("ward-facts-load".to_owned()).stack_size(STACK_BYTES);
            let loading: Vec<_> = self.0.into_iter().filter_map(|load| thread().spawn_scoped(scope, load).ok()).collect();
            let done = work();
            for load in loading {
                if let Err(payload) = load.join() {
                    std::panic::resume_unwind(payload);
                }
            }
            done
        })
    }
}

#[cfg(test)]
mod tests;
