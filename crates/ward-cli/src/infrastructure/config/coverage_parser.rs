//! The keys of a `coverage` or `crap` check: `report`, `minimum-branches` and `max`.

use crate::domain::config::{CoverageSettings, WardError};
use toml::{Table, Value};

const DEFAULT_MAX: u32 = 30;
const PERCENT: i64 = 100;

pub fn parse(at: &str, gate_type: &str, gate: &Table) -> Result<CoverageSettings, WardError> {
    let reports = if matches!(gate_type, "coverage" | "crap") { reports(at, gate)? } else { Vec::new() };
    Ok(CoverageSettings {
        reports,
        minimum_branches: minimum_branches(at, gate_type, gate)?,
        crap_max: (gate_type == "crap").then(|| max(at, gate)).transpose()?,
    })
}

fn minimum_branches(at: &str, gate_type: &str, gate: &Table) -> Result<Option<u32>, WardError> {
    let Some(value) = gate.get("minimum-branches") else { return Ok(None) };
    if gate_type != "coverage" {
        return Err(WardError::new(format!("'{at}.minimum-branches' is supported only for the coverage check")));
    }
    match value.as_integer().filter(|number| (0..=PERCENT).contains(number)) {
        Some(number) => Ok(u32::try_from(number).ok()),
        None => Err(WardError::new(format!("'{at}.minimum-branches' must be an integer from 0 to 100"))),
    }
}

fn max(at: &str, gate: &Table) -> Result<u32, WardError> {
    let Some(value) = gate.get("max") else { return Ok(DEFAULT_MAX) };
    value
        .as_integer()
        .and_then(|number| u32::try_from(number).ok())
        .filter(|number| *number >= 1)
        .ok_or_else(|| WardError::new(format!("'{at}.max' must be an integer of at least 1")))
}

fn reports(at: &str, gate: &Table) -> Result<Vec<String>, WardError> {
    let key = format!("{at}.report");
    match gate.get("report") {
        None => Ok(Vec::new()),
        Some(Value::String(path)) => Ok(vec![path_of(&key, Some(path))?]),
        Some(Value::Array(items)) if !items.is_empty() => items.iter().map(|item| path_of(&key, item.as_str())).collect(),
        Some(_) => Err(WardError::new(format!("'{key}' must be a path or a non-empty array of paths"))),
    }
}

/// A project-relative path with `.` and `..` resolved; it may not leave the project.
fn path_of(key: &str, value: Option<&str>) -> Result<String, WardError> {
    let message = format!("'{key}' must name files inside the project, relative to its root");
    let text = value.filter(|text| !text.trim().is_empty()).ok_or_else(|| WardError::new(message.clone()))?;
    let unified = text.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in unified.split('/').filter(|part| !part.is_empty() && *part != ".") {
        if part == ".." && parts.pop().is_none() {
            return Err(WardError::new(message));
        }
        if part != ".." {
            parts.push(part);
        }
    }
    if text.starts_with('/') || parts.is_empty() {
        return Err(WardError::new(message));
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(text: &str) -> Table {
        text.parse().expect("test TOML parses")
    }

    #[test]
    fn reports_are_relative_normalized_paths_and_other_types_have_none() {
        let parsed = parse("checks.c", "coverage", &gate("report = [\"a/./b.lcov\", \"out/*.xml\"]\nminimum-branches = 70")).expect("valid");
        assert_eq!((parsed.reports, parsed.minimum_branches), (vec!["a/b.lcov".to_owned(), "out/*.xml".to_owned()], Some(70)));
        assert!(parse("checks.c", "ward", &gate("report = \"x\"")).expect("valid").reports.is_empty());
        for bad in ["report = \"/abs\"", "report = \"../up\"", "report = \"\"", "report = []", "report = 3", "report = [1]"] {
            assert!(parse("checks.c", "crap", &gate(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn max_defaults_to_30_and_the_branch_minimum_is_for_coverage_only() {
        assert_eq!(parse("checks.c", "crap", &gate("")).expect("valid").crap_max, Some(30));
        assert_eq!(parse("checks.c", "crap", &gate("max = 12")).expect("valid").crap_max, Some(12));
        assert_eq!(parse("checks.c", "coverage", &gate("")).expect("valid").crap_max, None);
        assert_eq!(parse("checks.c", "crap", &gate("max = 0")).unwrap_err().to_string(), "'checks.c.max' must be an integer of at least 1");
        assert!(parse("checks.c", "crap", &gate("minimum-branches = 5")).is_err());
        assert_eq!(parse("checks.c", "coverage", &gate("minimum-branches = 101")).unwrap_err().to_string(), "'checks.c.minimum-branches' must be an integer from 0 to 100");
    }
}
