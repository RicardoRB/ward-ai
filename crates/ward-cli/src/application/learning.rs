//! Records each check in the learning ledger of its project and returns the prompts for rules that
//! failed repeatedly and are fixed again.

use crate::domain::gate::CheckReport;
use crate::domain::learning::{self, LearningOutcome, LearningStore};

pub struct LearningService {
    store: Box<dyn LearningStore>,
    clock: Box<dyn Fn() -> String>,
}

impl LearningService {
    /// `clock` gives the current instant in the form [`learning::instant`] writes.
    pub fn new(store: Box<dyn LearningStore>, clock: Box<dyn Fn() -> String>) -> LearningService {
        LearningService { store, clock }
    }

    /// Records `report` and prompts for failures repeated `threshold` times. A store failure
    /// disables learning for this run and is returned as a warning.
    pub fn learn(&self, report: &CheckReport, threshold: u32) -> LearningOutcome {
        let root = &report.project.root;
        let outcome = self.store.load(root).and_then(|ledger| {
            let outcome = learning::apply(&ledger.unwrap_or_default(), report, threshold, &(self.clock)());
            self.store.save(root, &outcome.ledger).map(|()| outcome)
        });
        match outcome {
            Ok(outcome) => {
                log::info!("event=learning-complete prompts={}", outcome.prompts.len());
                outcome
            }
            Err(message) => {
                log::warn!("event=learning-store-failure category=store-error");
                LearningOutcome { warnings: vec![format!("Learning disabled for this run: {message}")], ..LearningOutcome::default() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::{GateResult, GateStatus};
    use crate::domain::learning::LearningLedger;
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    struct Memory(Rc<RefCell<Option<LearningLedger>>>, bool);

    impl LearningStore for Memory {
        fn load(&self, _: &Path) -> Result<Option<LearningLedger>, String> {
            if self.1 { Err("Could not read learning store x".to_owned()) } else { Ok(self.0.borrow().clone()) }
        }

        fn save(&self, _: &Path, ledger: &LearningLedger) -> Result<(), String> {
            *self.0.borrow_mut() = Some(ledger.clone());
            Ok(())
        }
    }

    fn report() -> CheckReport {
        CheckReport::new(Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Uv, Framework::None), vec![GateResult::new("ward", GateStatus::Passed)])
    }

    #[test]
    fn saves_the_ledger_and_reports_a_store_failure_as_a_warning() {
        let saved = Rc::new(RefCell::new(None));
        let service = LearningService::new(Box::new(Memory(Rc::clone(&saved), false)), Box::new(|| "1970-01-01T00:00:00Z".to_owned()));
        assert!(service.learn(&report(), 3).warnings.is_empty());
        assert!(saved.borrow().is_some());
        let broken = LearningService::new(Box::new(Memory(saved, true)), Box::new(String::new));
        assert_eq!(broken.learn(&report(), 3).warnings, vec!["Learning disabled for this run: Could not read learning store x".to_owned()]);
    }
}
