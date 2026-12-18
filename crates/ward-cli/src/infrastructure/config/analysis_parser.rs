//! The keys of a `ward` check: the rules it runs, its architecture tables, and the keys it cannot
//! run yet.

use crate::domain::config::{AnalysisSettings, CacheSettings, FailOn, LayerBoundary, WardError};
use toml::{Table, Value};

const KEYS: [&str; 13] = [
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
    "honor-suppressions",
    "fail-on",
];
/// Keys the check accepts but the Rust build does not honour; a check that sets one is reported
/// as not available, never run without it.
const UNSUPPORTED: [&str; 0] = [];
const FAIL_ON: &str = "fail-on";
const RULE_PREFIX: &str = "ward:";

pub fn parse(at: &str, gate_type: &str, gate: &Table) -> Result<AnalysisSettings, WardError> {
    if gate_type != "ward" {
        if gate.contains_key(FAIL_ON) {
            return Err(WardError::new(format!("'{at}.{FAIL_ON}' is only supported for the ward check")));
        }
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
        architecture_file: architecture_file(at, gate)?,
        unsupported: UNSUPPORTED.iter().filter(|key| gate.contains_key(**key)).map(|key| (*key).to_owned()).collect(),
        layers: layers(at, gate)?,
        cycle_roots: cycle_roots(at, gate)?,
        independence: independence(at, gate)?,
        named: Vec::new(),
        production_only: false,
        honor_suppressions: honor_suppressions(at, gate)?,
        fail_on: fail_on(at, gate)?,
        cache: CacheSettings::default(),
    })
}

/// `fail-on`: `error` (the default) or `warning`.
fn fail_on(at: &str, gate: &Table) -> Result<FailOn, WardError> {
    match gate.get(FAIL_ON).map(|value| value.as_str().map(|text| text.trim().to_ascii_lowercase())) {
        None => Ok(FailOn::Error),
        Some(Some(text)) if text == "error" => Ok(FailOn::Error),
        Some(Some(text)) if text == "warning" => Ok(FailOn::Warning),
        Some(_) => Err(WardError::new(format!("'{at}.{FAIL_ON}' must be one of error and warning"))),
    }
}

/// `honor-suppressions`: on unless the check says `false`.
fn honor_suppressions(at: &str, gate: &Table) -> Result<bool, WardError> {
    match gate.get("honor-suppressions") {
        None => Ok(true),
        Some(value) => value.as_bool().ok_or_else(|| WardError::new(format!("'{at}.honor-suppressions' must be true or false"))),
    }
}

/// `architecture-file`, a relative path that stays inside the project.
fn architecture_file(at: &str, gate: &Table) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("architecture-file") else { return Ok(None) };
    match value.as_str() {
        Some(path) if !path.trim().is_empty() && !path.starts_with('/') && !path.contains("..") => Ok(Some(path.to_owned())),
        _ => Err(WardError::new(format!("'{at}.architecture-file' must be a relative path inside the project, such as ward-architecture.toml"))),
    }
}

fn tables<'a>(key: &str, value: &'a Value) -> Result<Vec<&'a Table>, WardError> {
    let invalid = || WardError::new(format!("'{key}' must be an array of tables"));
    value.as_array().ok_or_else(invalid)?.iter().map(|item| item.as_table().ok_or_else(invalid)).collect()
}

fn reject_unknown(key: &str, table: &Table, allowed: &[&str], what: &str) -> Result<(), WardError> {
    match table.keys().find(|name| !allowed.contains(&name.as_str())) {
        Some(name) => Err(WardError::new(format!("'{key}.{name}' is not a key of {what}. Supported keys: [{}]", allowed.join(", ")))),
        None => Ok(()),
    }
}

fn layers(at: &str, gate: &Table) -> Result<Vec<LayerBoundary>, WardError> {
    let key = format!("{at}.layers");
    let Some(value) = gate.get("layers") else { return Ok(Vec::new()) };
    tables(&key, value)?
        .into_iter()
        .map(|table| {
            reject_unknown(&key, table, &["from", "forbidden"], "a layer boundary")?;
            Ok((layer_names(&key, table, "from")?, layer_names(&key, table, "forbidden")?))
        })
        .collect()
}

fn layer_names(key: &str, table: &Table, name: &str) -> Result<Vec<String>, WardError> {
    let items = table.get(name).and_then(Value::as_array).filter(|items| !items.is_empty()).ok_or_else(|| WardError::new(format!("'{key}.{name}' must be a non-empty array of layer names")))?;
    items
        .iter()
        .map(|item| {
            let layer = item.as_str().ok_or_else(|| WardError::new(format!("'{key}.{name}' must contain only layer names")))?;
            let plain = !layer.is_empty() && layer != "." && layer != ".." && layer.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
            if plain { Ok(layer.to_owned()) } else { Err(WardError::new(format!("'{key}': '{name}' names '{layer}', which is not a plain directory name"))) }
        })
        .collect()
}

fn cycle_roots(at: &str, gate: &Table) -> Result<Vec<String>, WardError> {
    let key = format!("{at}.cycles");
    let Some(value) = gate.get("cycles") else { return Ok(Vec::new()) };
    let table = value.as_table().ok_or_else(|| WardError::new(format!("'{key}' must be a table with roots")))?;
    reject_unknown(&key, table, &["roots"], "this table")?;
    directories(&format!("{key}.roots"), table.get("roots"), 1)
}

fn independence(at: &str, gate: &Table) -> Result<Vec<Vec<String>>, WardError> {
    let key = format!("{at}.independence");
    let Some(value) = gate.get("independence") else { return Ok(Vec::new()) };
    tables(&key, value)?
        .into_iter()
        .map(|table| {
            reject_unknown(&key, table, &["modules"], "this table")?;
            directories(&format!("{key}.modules"), table.get("modules"), 2)
        })
        .collect()
}

/// Project-relative directories, without `./` in front or `/` behind.
fn directories(key: &str, value: Option<&Value>, minimum: usize) -> Result<Vec<String>, WardError> {
    let items = value.and_then(Value::as_array).filter(|items| items.len() >= minimum).ok_or_else(|| WardError::new(format!("'{key}' must be an array of at least {minimum} project-relative directories")))?;
    items
        .iter()
        .map(|item| {
            let text = item.as_str().ok_or_else(|| WardError::new(format!("'{key}' must contain only directory names")))?;
            let mut path = text.replace('\\', "/");
            while let Some(rest) = path.strip_prefix("./") {
                path = rest.to_owned();
            }
            while path.len() > 1 && path.ends_with('/') {
                path.pop();
            }
            let inside = path == "." || !path.is_empty() && !path.starts_with('/') && !path.contains([',', ';']) && path.split('/').all(|part| part != "..");
            if inside { Ok(path) } else { Err(WardError::new(format!("'{key}' names '{text}', which is not a project-relative directory"))) }
        })
        .collect()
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
            &table("rules = [\"ward:python/a\"]\nrules-file = \"cfg/r.toml\"\njava-classpath = \"t/c.txt\"\narchitecture-file = \"a.toml\"\n"),
        )
        .unwrap();
        assert_eq!(settings.rules, ["ward:python/a"]);
        assert_eq!(settings.rules_file.as_deref(), Some("cfg/r.toml"));
        assert_eq!(settings.architecture_file.as_deref(), Some("a.toml"));
        assert_eq!(settings.java_classpath.as_deref(), Some("t/c.txt"));
        assert!(settings.unsupported.is_empty());
    }

    #[test]
    fn honor_suppressions_is_on_unless_the_check_turns_it_off() {
        assert!(parse("checks.w", "ward", &table("")).unwrap().honor_suppressions);
        assert!(!parse("checks.w", "ward", &table("honor-suppressions = false")).unwrap().honor_suppressions);
        assert_eq!(error("honor-suppressions = \"no\""), "'checks.w.honor-suppressions' must be true or false");
    }

    #[test]
    fn fail_on_is_error_unless_the_check_says_warning() {
        let read = |text: &str| parse("checks.w", "ward", &table(text)).unwrap().fail_on;
        assert_eq!((read(""), read("fail-on = \"error\""), read("fail-on = \" Warning \"")), (FailOn::Error, FailOn::Error, FailOn::Warning));
        for value in ["\"note\"", "\"\"", "true"] {
            assert_eq!(error(&format!("fail-on = {value}")), "'checks.w.fail-on' must be one of error and warning");
        }
        let other = parse("checks.p", "pytest", &table("fail-on = \"warning\""));
        assert_eq!(other.unwrap_err().0, "'checks.p.fail-on' is only supported for the ward check");
    }

    #[test]
    fn the_java_classpath_file_must_stay_inside_the_project() {
        for path in ["\"/abs\"", "\"../up\"", "\" \"", "3"] {
            assert_eq!(error(&format!("java-classpath = {path}")), "'checks.w.java-classpath' must be a relative path inside the project, such as target/classpath.txt");
        }
    }

    #[test]
    fn the_architecture_tables_are_read_as_0_12_x_reads_them() {
        let settings = parse("checks.w", "ward", &table("[[layers]]\nfrom = [\"domain\"]\nforbidden = [\"infrastructure\", \"adapter\"]\n[cycles]\nroots = [\"./src/main/java/\"]\n[[independence]]\nmodules = [\"a\", \"b/\"]\n")).unwrap();
        assert_eq!(settings.layers, [(vec!["domain".to_owned()], vec!["infrastructure".to_owned(), "adapter".to_owned()])]);
        assert_eq!((settings.cycle_roots, settings.independence), (vec!["src/main/java".to_owned()], vec![vec!["a".to_owned(), "b".to_owned()]]));
        assert_eq!(error("[[layers]]\nfrom = [\"a/b\"]\nforbidden = [\"c\"]\n"), "'checks.w.layers': 'from' names 'a/b', which is not a plain directory name");
        assert_eq!(error("[[layers]]\nfrom = []\nforbidden = [\"c\"]\n"), "'checks.w.layers.from' must be a non-empty array of layer names");
        assert_eq!(error("[[layers]]\nto = 1\n"), "'checks.w.layers.to' is not a key of a layer boundary. Supported keys: [from, forbidden]");
        assert_eq!(error("cycles = []"), "'checks.w.cycles' must be a table with roots");
        assert_eq!(error("[cycles]\nroots = [\"../x\"]\n"), "'checks.w.cycles.roots' names '../x', which is not a project-relative directory");
        assert_eq!(error("[[independence]]\nmodules = [\"a\"]\n"), "'checks.w.independence.modules' must be an array of at least 2 project-relative directories");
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
            assert_eq!(error(&format!("architecture-file = {path}")), "'checks.w.architecture-file' must be a relative path inside the project, such as ward-architecture.toml");
        }
    }
}
