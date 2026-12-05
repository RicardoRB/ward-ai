//! The keys of a `ward` check: the rules it runs and the architecture tables it cannot run yet.

use crate::domain::config::{AnalysisSettings, WardError};
use toml::{Table, Value};

const KEYS: [&str; 11] = [
    "uses",
    "enabled",
    "profiles",
    "rules",
    "java-classpath",
    "rules-file",
    "architecture-file",
    "layers",
    "paths",
    "cycles",
    "independence",
];
/// Keys the check accepts but the Rust build does not honour; a check that sets one is reported
/// as not available, never run without it.
const UNSUPPORTED: [&str; 4] = ["architecture-file", "layers", "cycles", "independence"];
const RULE_PREFIX: &str = "ward:";

pub fn parse(at: &str, gate_type: &str, gate: &Table) -> Result<AnalysisSettings, WardError> {
    if gate_type != "ward" {
        return Ok(AnalysisSettings::default());
    }
    if let Some(key) = gate.keys().find(|key| !KEYS.contains(&key.as_str())) {
        return Err(WardError::new(format!(
            "'{at}.{key}' is not a key of an analysis check. Supported keys: [{}]",
            KEYS.join(", ")
        )));
    }
    Ok(AnalysisSettings {
        rules: rules(at, gate)?,
        rules_file: rules_file(at, gate)?,
        java_classpath: java_classpath(at, gate)?,
        unsupported: UNSUPPORTED.iter().filter(|key| gate.contains_key(**key)).map(|key| (*key).to_owned()).collect(),
    })
}

fn rules(at: &str, gate: &Table) -> Result<Vec<String>, WardError> {
    let key = format!("{at}.rules");
    let Some(value) = gate.get("rules") else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(WardError::new(format!("'{key}' must be an array of ward rule ids")));
    };
    if items.is_empty() {
        return Err(WardError::new(format!("'{key}' must not be empty")));
    }
    items
        .iter()
        .map(|item| {
            item.as_str()
                .filter(|id| id.starts_with(RULE_PREFIX) && id.len() > RULE_PREFIX.len())
                .map(str::to_owned)
                .ok_or_else(|| WardError::new(format!("'{key}' must contain only ward rule ids such as ward:java/method-length")))
        })
        .collect()
}

fn java_classpath(at: &str, gate: &Table) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("java-classpath") else {
        return Ok(None);
    };
    match value.as_str().filter(|path| !path.trim().is_empty() && !path.starts_with('/') && !path.contains("..")) {
        Some(path) => Ok(Some(path.to_owned())),
        None => Err(WardError::new(format!("'{at}.java-classpath' must be a relative path inside the project, such as target/classpath.txt"))),
    }
}

fn rules_file(at: &str, gate: &Table) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("rules-file") else {
        return Ok(None);
    };
    match value.as_str().filter(|path| !path.trim().is_empty() && !path.starts_with('/') && !path.contains("..")) {
        Some(path) => Ok(Some(path.to_owned())),
        None => Err(WardError::new(format!("'{at}.rules-file' must be a relative path inside the project, such as ward-rules.toml"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        text.parse().unwrap()
    }

    fn error(text: &str) -> String {
        parse("checks.w", "ward", &table(text)).unwrap_err().0
    }

    #[test]
    fn a_check_of_another_type_has_no_analysis_settings() {
        assert_eq!(parse("checks.w", "pytest", &table("anything = 1")).unwrap(), AnalysisSettings::default());
    }

    #[test]
    fn rules_and_the_rules_file_are_read_and_unsupported_tables_are_named() {
        let settings = parse(
            "checks.w",
            "ward",
            &table("rules = [\"ward:python/a\"]\nrules-file = \"cfg/r.toml\"\ncycles = []\nlayers = []\n"),
        )
        .unwrap();
        assert_eq!(settings.rules, ["ward:python/a"]);
        assert_eq!(settings.rules_file.as_deref(), Some("cfg/r.toml"));
        assert_eq!(settings.unsupported, ["layers", "cycles"]);
    }

    #[test]
    fn the_java_classpath_file_is_read_and_must_stay_inside_the_project() {
        let settings = parse("checks.w", "ward", &table("java-classpath = \"target/classpath.txt\"")).unwrap();
        assert_eq!(settings.java_classpath.as_deref(), Some("target/classpath.txt"));
        assert!(settings.unsupported.is_empty());
        for path in ["\"/abs\"", "\"../up\"", "\" \"", "3"] {
            assert_eq!(error(&format!("java-classpath = {path}")), "'checks.w.java-classpath' must be a relative path inside the project, such as target/classpath.txt");
        }
    }

    #[test]
    fn bad_keys_and_values_are_configuration_errors() {
        assert!(error("colour = 1").starts_with("'checks.w.colour' is not a key of an analysis check. Supported keys: [uses,"));
        assert_eq!(error("rules = 1"), "'checks.w.rules' must be an array of ward rule ids");
        assert_eq!(error("rules = []"), "'checks.w.rules' must not be empty");
        assert_eq!(error("rules = [\"python/a\"]"), "'checks.w.rules' must contain only ward rule ids such as ward:java/method-length");
        for path in ["\"/abs\"", "\"../up\"", "\" \"", "3"] {
            assert_eq!(error(&format!("rules-file = {path}")), "'checks.w.rules-file' must be a relative path inside the project, such as ward-rules.toml");
        }
    }
}
