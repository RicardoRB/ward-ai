//! The three scenarios of every matrix cell: a clean run passes, an untested file fails coverage,
//! and the seeded violations fail the gates that are not exempt.

use crate::project::Project;
use crate::report::Report;
use std::io;
use std::path::Path;

/// How the coverage scenario takes its file back out of the project.
#[derive(Clone, Copy)]
pub enum Cleanup {
    /// Delete the files the tree added (the project is not a Git checkout).
    Remove,
    /// Put the fixture's own file back where the tree replaced it.
    Restore,
}

/// Every selected gate passes on the clean project.
pub fn assert_clean(report: &Report) {
    assert!(!report.gates.is_empty(), "no gate ran on the clean project:\n{}", report.raw);
    assert_eq!(report.not_passed(), Vec::<&str>::new(), "gates that fail on the clean project\n{}", report.raw);
}

/// The gates of the clean run that the seeded violations must fail: all but the `exempt` ones.
pub fn gates_to_fail(clean: &Report, exempt: &[&str]) -> Vec<String> {
    clean.names().into_iter().filter(|gate| !exempt.contains(gate)).map(str::to_owned).collect()
}

/// Every gate of `expected` ended with one of the `accepted` statuses in `seeded`.
pub fn assert_caught(seeded: &Report, expected: &[String], accepted: &[&str]) {
    for gate in expected {
        let status = seeded.status(gate).unwrap_or("not run");
        assert!(accepted.contains(&status), "seeded violation for gate {gate} ended {status}, not {accepted:?}\n{}", seeded.raw);
    }
}

/// Adds only `untested` and checks that `coverage` (the gate's name) fails with a finding that
/// names each text of `findings`; then takes the files back out.
///
/// # Errors
/// When the project cannot be copied into, checked or cleaned up.
pub fn assert_untested_fails_coverage(project: &Project, coverage: &str, untested: &Path, fixture: &Path, findings: &[&str], cleanup: Cleanup) -> io::Result<()> {
    project.copy_in(untested)?;
    let (run, report) = project.check()?;
    assert_eq!(report.status(coverage), Some("FAILED"), "{coverage} with an untested file\n{}", run.output());
    for text in findings {
        assert!(run.stdout.contains(text), "coverage finding lacks {text:?}\n{}", run.stdout);
    }
    match cleanup {
        Cleanup::Remove => crate::tree::remove(untested, project.dir()),
        Cleanup::Restore => crate::tree::restore(untested, fixture, project.dir()),
    }
}

/// Runs `cell` for each of `cells`, so one failing cell does not hide the others, and fails with
/// every failing cell's label at the end.
///
/// # Panics
/// When no cell was selected (the selection names nothing the matrix holds) or a cell failed.
pub fn run_cells<T>(selection: &str, cells: &[T], label: impl Fn(&T) -> String, cell: impl Fn(&T)) {
    assert!(!cells.is_empty(), "no row of the matrix is for {selection}");
    let mut failed = Vec::new();
    for item in cells {
        log::info!("== cell {}", label(item));
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cell(item))).is_err() {
            failed.push(label(item));
        }
    }
    assert!(failed.is_empty(), "{} of {} cells failed: {failed:?}", failed.len(), cells.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(statuses: &[(&str, &str)]) -> Report {
        let checks: Vec<String> = statuses.iter().map(|(n, s)| format!(r#"{{"name":"{n}","status":"{s}"}}"#)).collect();
        Report::parse(&format!(r#"{{"checks":[{}]}}"#, checks.join(","))).expect("a report")
    }

    #[test]
    fn exempt_gates_are_not_expected_to_fail() {
        let clean = report(&[("compile", "PASSED"), ("coverage", "PASSED"), ("ward", "PASSED")]);
        assert_eq!(gates_to_fail(&clean, &["compile", "coverage"]), ["ward"]);
    }

    #[test]
    fn a_gate_that_passes_on_violations_is_named() {
        let seeded = report(&[("ward", "PASSED")]);
        let caught = std::panic::catch_unwind(|| assert_caught(&seeded, &["ward".to_owned()], &["FAILED"]));
        assert!(caught.is_err());
    }

    #[test]
    fn an_execution_error_counts_only_where_it_is_accepted() {
        let seeded = report(&[("eslint", "EXECUTION_ERROR")]);
        assert_caught(&seeded, &["eslint".to_owned()], &["FAILED", "EXECUTION_ERROR"]);
        assert!(std::panic::catch_unwind(|| assert_caught(&seeded, &["eslint".to_owned()], &["FAILED"])).is_err());
    }

    #[test]
    fn a_clean_run_with_a_failing_gate_is_rejected() {
        let failing = report(&[("tests", "FAILED")]);
        assert!(std::panic::catch_unwind(|| assert_clean(&failing)).is_err());
        assert_clean(&report(&[("tests", "PASSED")]));
    }
}
