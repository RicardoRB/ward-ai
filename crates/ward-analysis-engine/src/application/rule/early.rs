//! The load of the type facts that a check after an edit starts before it reads what the other
//! files declare, so it goes beside all that follows.
use super::engine::{RuleEngine, by_language, typed_facts};
use super::frontend::FrontendSupport;
use crate::domain::rule::RuleDefinition;
use ward_analysis_api::domain::ir::SourceUnit;

/// The stack of a thread that loads facts: that of the run's workers.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// The loads that a run is sure to need, not started yet.
pub struct EarlyLoads(Vec<Box<dyn FnOnce() + Send>>);

impl RuleEngine {
    /// The loads of the type facts that the `edited` files among `units` are sure to need, decided
    /// here (see [`TypeFacts::load_early`](ward_analysis_api::domain::port::TypeFacts::load_early)):
    /// none for a file that no rule of `rules` reads types for, and none with one thread, where the
    /// facts load after the preparation.
    #[must_use]
    pub fn early_loads(&self, (frontends, rules): (&[FrontendSupport], &[RuleDefinition]), units: &[SourceUnit], edited: &[String]) -> EarlyLoads {
        if self.limit().threads() <= 1 || edited.is_empty() {
            return EarlyLoads(Vec::new());
        }
        let targets: Vec<&SourceUnit> = units.iter().filter(|unit| edited.iter().any(|path| path == unit.path())).collect();
        let support = by_language(frontends);
        EarlyLoads(typed_facts(&support, rules, &targets).into_iter().filter_map(|(_, facts, own)| facts.load_early(&own)).collect())
    }
}

impl EarlyLoads {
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
