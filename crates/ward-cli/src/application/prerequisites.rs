//! Explains a gate that could not run because its executable is missing.

use crate::domain::gate::{GateResult, GateStatus, Prerequisite};

/// Returns the result, with a prerequisite and a summary when the executable could not start.
/// Like the Java build, the explained result is rebuilt from a bare record: its type is its name.
pub fn attach(result: GateResult) -> GateResult {
    if result.status != GateStatus::Unavailable || result.prerequisite.is_some() {
        return result;
    }
    let Some(program) = result.command.first() else {
        return result;
    };
    let executable = program.rsplit(['/', '\\']).next().unwrap_or(program).to_owned();
    let remediation = format!("Install {executable} or add it to PATH.");
    let summary = format!("Gate '{}' could not start '{executable}'. {remediation}", result.name);
    GateResult {
        gate_type: result.name.clone(),
        scope: None,
        summary: Some(summary),
        prerequisite: Some(Prerequisite { executable, remediation }),
        ..result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unavailable(command: &[&str]) -> GateResult {
        GateResult {
            command: command.iter().map(|part| (*part).to_owned()).collect(),
            ..GateResult::new("lint", GateStatus::Unavailable).with_type("mypy")
        }
    }

    #[test]
    fn a_missing_executable_is_named_with_its_remediation() {
        let result = attach(unavailable(&["/opt/bin/mypy", "src"]));
        let prerequisite = result.prerequisite.expect("prerequisite");
        assert_eq!(prerequisite.executable, "mypy");
        assert_eq!(prerequisite.remediation, "Install mypy or add it to PATH.");
        assert_eq!(result.summary.as_deref(), Some("Gate 'lint' could not start 'mypy'. Install mypy or add it to PATH."));
        assert_eq!(result.gate_type, "lint");
    }

    #[test]
    fn windows_separators_are_stripped_too() {
        let result = attach(unavailable(&["C:\\tools\\mypy.exe"]));
        assert_eq!(result.prerequisite.map(|p| p.executable).as_deref(), Some("mypy.exe"));
    }

    #[test]
    fn other_results_and_gates_without_a_command_are_untouched() {
        let passed = GateResult::new("lint", GateStatus::Passed);
        assert_eq!(attach(passed.clone()), passed);
        let bare = unavailable(&[]);
        assert_eq!(attach(bare.clone()), bare);
        let explained = attach(unavailable(&["x"]));
        assert_eq!(attach(explained.clone()), explained);
    }
}
