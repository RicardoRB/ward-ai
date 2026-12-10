//! Runs gates in order and collects their results; a failing gate does not stop the others
//! unless fail-fast is set.

use crate::application::prerequisites;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::project::Project;
use std::time::Instant;

/// Observes the gates as they finish. It never changes the result of the run.
pub trait CheckProgress {
    fn gate_finished(&mut self, result: &GateResult);
}

/// The listener of a run that prints nothing.
pub struct NoProgress;

impl CheckProgress for NoProgress {
    fn gate_finished(&mut self, _: &GateResult) {}
}

/// Runs every gate in order. With `fail_fast`, every gate after the first one that did not pass is
/// reported as not run. (The Java runner may run gates at once under `--jobs`; the report does
/// not depend on that, so this runner is serial.)
pub fn run(
    project: &Project,
    gates: &[Box<dyn QualityGate>],
    fail_fast: bool,
    progress: &mut dyn CheckProgress,
) -> Vec<GateResult> {
    let mut results = Vec::with_capacity(gates.len());
    for (index, gate) in gates.iter().enumerate() {
        let result = execute(gate.as_ref(), project);
        progress.gate_finished(&result);
        let stop = fail_fast && result.status != GateStatus::Passed;
        results.push(result);
        if stop {
            for skipped in &gates[index + 1..] {
                let result = not_run(skipped.name());
                progress.gate_finished(&result);
                results.push(result);
            }
            break;
        }
    }
    results
}

/// Native gates report no duration; give them the time measured here, so the report never shows
/// 0 ms for a gate that ran.
fn execute(gate: &dyn QualityGate, project: &Project) -> GateResult {
    let start = Instant::now();
    let result = prerequisites::attach(gate.execute(project));
    if result.duration.is_zero() && result.status != GateStatus::Skipped {
        let elapsed = start.elapsed();
        return result.with_duration(elapsed);
    }
    result
}

fn not_run(name: &str) -> GateResult {
    GateResult { summary: Some("not run (fail-fast)".to_owned()), ..GateResult::new(name, GateStatus::Skipped) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;
    use std::time::Duration;

    struct Fixed(&'static str, GateStatus, Duration);

    impl QualityGate for Fixed {
        fn name(&self) -> &str {
            self.0
        }
        fn execute(&self, _: &Project) -> GateResult {
            GateResult::new(self.0, self.1).with_duration(self.2)
        }
    }

    struct Collect(Vec<String>);

    impl CheckProgress for Collect {
        fn gate_finished(&mut self, result: &GateResult) {
            self.0.push(format!("{}:{}", result.name, result.status.name()));
        }
    }

    fn project() -> Project {
        Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None)
    }

    fn gates(statuses: &[GateStatus]) -> Vec<Box<dyn QualityGate>> {
        let names = ["a", "b", "c"];
        statuses.iter().zip(names).map(|(status, name)| Box::new(Fixed(name, *status, Duration::from_millis(1))) as Box<dyn QualityGate>).collect()
    }

    #[test]
    fn every_gate_runs_in_order_and_is_reported_as_it_finishes() {
        let mut progress = Collect(Vec::new());
        let results = run(&project(), &gates(&[GateStatus::Failed, GateStatus::Passed]), false, &mut progress);
        assert_eq!(results.len(), 2);
        assert_eq!(progress.0, ["a:FAILED", "b:PASSED"]);
    }

    #[test]
    fn fail_fast_reports_the_rest_as_not_run_with_the_name_as_type() {
        let mut progress = Collect(Vec::new());
        let results = run(&project(), &gates(&[GateStatus::Passed, GateStatus::Failed, GateStatus::Passed]), true, &mut progress);
        assert_eq!(progress.0, ["a:PASSED", "b:FAILED", "c:SKIPPED"]);
        assert_eq!((results[2].summary.as_deref(), results[2].gate_type.as_str()), (Some("not run (fail-fast)"), "c"));
    }

    #[test]
    fn fail_fast_with_only_passing_gates_runs_them_all() {
        let results = run(&project(), &gates(&[GateStatus::Passed, GateStatus::Passed]), true, &mut NoProgress);
        assert!(results.iter().all(GateResult::passed));
    }

    #[test]
    fn a_gate_without_a_duration_gets_the_measured_one_but_a_skipped_gate_keeps_zero() {
        let ran = Box::new(Fixed("a", GateStatus::Passed, Duration::ZERO)) as Box<dyn QualityGate>;
        let skipped = Box::new(Fixed("b", GateStatus::Skipped, Duration::ZERO)) as Box<dyn QualityGate>;
        let results = run(&project(), &[ran, skipped], false, &mut NoProgress);
        assert!(!results[0].duration.is_zero());
        assert!(results[1].duration.is_zero());
    }
}
