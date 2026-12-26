//! Parses one `[checks.<name>]` table.

use super::analysis_parser;
use super::api_compat_parser;
use super::coverage_parser;
use super::dependency_parser;
use super::openapi_parser;
use super::secrets_parser;
use crate::domain::command_line;
use crate::domain::command_type;
use crate::domain::config::{GateConfiguration, PartialGateConfiguration, WardError, DEFAULT_PROFILE};
use crate::domain::gate_definitions;
use crate::domain::node_tools;
use std::collections::BTreeMap;
use toml::{Table, Value};

/// Types whose `command` may be left out because Ward runs them itself.
const COMMAND_LESS: [&str; 10] = [
    "ward", "ward-format", "crap", "coverage", "secrets", "vulnerabilities", "dependency-trust", "build-policy", "license",
    "api-compat",
];
const OPENAPI_TYPES: [&str; 3] = ["openapi-lint", "openapi-diff", "openapi-compat"];
const MINIMUM_TYPES: [&str; 8] =
    ["stryker", "mutation", "mutmut", "cargo-mutants", "stryker-net", "coverage", "swift-coverage", "android-coverage"];
const REQUIRED_MINIMUM: [&str; 3] = ["coverage", "swift-coverage", "android-coverage"];
const PARTIAL_KEYS: [&str; 6] = ["match", "full", "args", "item", "command", "separator"];

pub fn parse(name: &str, gate: &Table) -> Result<GateConfiguration, WardError> {
    let at = format!("checks.{name}");
    reject_removed(&at, gate)?;
    let uses = uses(name, &at, gate)?;
    let command = command(&at, gate, uses.as_deref())?;
    let gate_type = uses.unwrap_or_else(|| command_type::infer(&command));
    let enabled = enabled(&at, gate)?;
    Ok(GateConfiguration {
        name: name.to_owned(),
        enabled,
        profiles: profiles(&at, gate)?,
        partial: partial(&at, gate)?,
        minimum: minimum(&at, &gate_type, gate)?,
        package_minimums: package_minimums(&at, &gate_type, gate)?,
        analysis: analysis_parser::parse(&at, &gate_type, gate)?,
        exclude_paths: exclude_paths(&at, &gate_type, gate)?,
        secrets: secrets_parser::parse(&at, &gate_type, gate)?,
        coverage: coverage_parser::parse(&at, &gate_type, gate)?,
        dependencies: dependency_parser::parse(&at, &gate_type, gate, &command)?,
        openapi: openapi_parser::parse(&at, &gate_type, gate, enabled)?,
        api_compat: api_compat_parser::parse(&at, &gate_type, gate)?,
        platform: platform(&at, &gate_type, gate, &command)?,
        directory: directory(&at, &gate_type, gate)?,
        gate_type,
        command,
    })
}

/// The `directory` of a check that runs in a package below the project root, or reads its report.
fn directory(at: &str, gate_type: &str, gate: &Table) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("directory") else {
        return Ok(None);
    };
    let key = format!("{at}.directory");
    if !node_tools::TYPES.contains(&gate_type) && gate_type != "coverage" {
        return Err(WardError::new(format!("'{key}' is only supported for the tsc, vitest, stryker and coverage checks")));
    }
    let text = value.as_str().ok_or_else(|| WardError::new(format!("'{key}' must be a project-relative directory")))?;
    let path = text.replace('\\', "/");
    let path = path.trim_start_matches("./").trim_end_matches('/');
    let inside = !path.is_empty() && path != "." && !path.starts_with('/') && !path.contains(':') && path.split('/').all(|part| !part.is_empty() && part != "..");
    if !inside {
        return Err(WardError::new(format!("'{key}' names '{text}', which is not a project-relative directory below the root")));
    }
    log::debug!("event=check-directory check={at} directory={path}");
    Ok(Some(path.to_owned()))
}

const PLATFORMS: [&str; 2] = ["iOS Simulator", "macOS"];
const DESTINATION: &str = "-destination";

/// The `platform` of an `xcodebuild-test` check, which it needs unless its command names a `-destination`.
fn platform(at: &str, gate_type: &str, gate: &Table, command: &[String]) -> Result<Option<String>, WardError> {
    let key = format!("{at}.platform");
    let allowed = format!("; use one of {}", PLATFORMS.join(", "));
    let xcode = gate_type == "xcodebuild-test";
    let Some(value) = gate.get("platform") else {
        if xcode && !command.iter().any(|token| token == DESTINATION) {
            return Err(WardError::new(format!("'{key}' is required unless the command has {DESTINATION}{allowed}")));
        }
        return Ok(None);
    };
    if !xcode {
        return Err(WardError::new(format!("'{key}' is only supported for xcodebuild-test checks")));
    }
    match value.as_str() {
        Some(label) if PLATFORMS.contains(&label) => Ok(Some(label.to_owned())),
        _ => Err(WardError::new(format!("'{key}' is not supported{allowed}"))),
    }
}

fn reject_removed(at: &str, gate: &Table) -> Result<(), WardError> {
    if gate.contains_key("partial") {
        return Err(WardError::new(format!(
            "'{at}.partial' is no longer supported; use '{at}.paths' with 'match' and 'full' instead"
        )));
    }
    if gate.contains_key("root") {
        return Err(WardError::new(format!(
            "'{at}.root' is no longer supported: it only located a directory that Ward no longer reads; delete the key"
        )));
    }
    Ok(())
}

fn uses(name: &str, at: &str, gate: &Table) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("uses") else {
        let native = (name == "vulnerabilities" || name == "dependency-trust") && !gate.contains_key("command");
        return Ok(native.then(|| name.to_owned()));
    };
    match value.as_str().filter(|uses| gate_definitions::is_supported(uses)) {
        Some(uses) => Ok(Some(uses.to_owned())),
        None => Err(WardError::new(format!(
            "'{at}.uses' must be one of the supported types: [{}]",
            gate_definitions::ids().join(", ")
        ))),
    }
}

fn command(at: &str, gate: &Table, uses: Option<&str>) -> Result<Vec<String>, WardError> {
    if let Some(kind) = uses.filter(|kind| OPENAPI_TYPES.contains(kind)) {
        return native_check(at, gate, kind);
    }
    let Some(value) = gate.get("command") else {
        return if uses.is_some_and(|kind| COMMAND_LESS.contains(&kind) || node_tools::TYPES.contains(&kind)) {
            Ok(Vec::new())
        } else {
            Err(WardError::new(format!("'{at}.command' is required")))
        };
    };
    let command = match value {
        Value::String(line) => command_line::tokenize(line)?,
        Value::Array(items) => strings_of(items, &format!("'{at}.command' array must contain only strings"))?,
        _ => return Err(WardError::new(format!("'{at}.command' must be a string or an array of strings"))),
    };
    if command.first().is_none_or(|first| first.trim().is_empty()) {
        return Err(WardError::new(format!("'{at}.command' must not be empty")));
    }
    Ok(command)
}

/// The check runs inside Ward, so a command has nothing to run.
fn native_check(at: &str, gate: &Table, kind: &str) -> Result<Vec<String>, WardError> {
    if gate.contains_key("command") {
        let reason = if kind == "openapi-lint" {
            "openapi-lint runs Ward's own rules".to_owned()
        } else {
            format!("{kind} compares the spec with Ward's own rules")
        };
        return Err(WardError::new(format!("'{at}.command' is not allowed: {reason}.")));
    }
    Ok(Vec::new())
}

fn strings_of(items: &[Value], message: &str) -> Result<Vec<String>, WardError> {
    items.iter().map(|item| item.as_str().map(str::to_owned).ok_or_else(|| WardError::new(message))).collect()
}

fn enabled(at: &str, gate: &Table) -> Result<bool, WardError> {
    match gate.get("enabled") {
        None => Ok(true),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(WardError::new(format!("'{at}.enabled' must be true or false"))),
    }
}

fn profiles(at: &str, gate: &Table) -> Result<Vec<String>, WardError> {
    let Some(value) = gate.get("profiles") else {
        return Ok(vec![DEFAULT_PROFILE.to_owned()]);
    };
    let key = format!("{at}.profiles");
    let Value::Array(items) = value else {
        return Err(WardError::new(format!("'{key}' must be a non-empty array of non-blank strings")));
    };
    if items.is_empty() {
        return Err(WardError::new(format!("'{key}' must not be empty")));
    }
    let mut profiles: Vec<String> = Vec::new();
    for item in items {
        let profile = item.as_str().map(str::trim).filter(|p| !p.is_empty());
        let profile = profile.ok_or_else(|| WardError::new(format!("'{key}' must contain only non-blank strings")))?;
        if !profiles.iter().any(|known| known == profile) {
            profiles.push(profile.to_owned());
        }
    }
    Ok(profiles)
}

/// `exclude-paths` of a `secrets` check; other types do not read it.
fn exclude_paths(at: &str, gate_type: &str, gate: &Table) -> Result<Vec<String>, WardError> {
    let Some(value) = gate.get("exclude-paths").filter(|_| gate_type == "secrets") else {
        return Ok(Vec::new());
    };
    let message = format!("'{at}.exclude-paths' must be an array of glob strings");
    match value {
        Value::Array(items) => strings_of(items, &message),
        _ => Err(WardError::new(message)),
    }
}

fn minimum(at: &str, gate_type: &str, gate: &Table) -> Result<Option<i64>, WardError> {
    let key = format!("{at}.minimum");
    let Some(value) = gate.get("minimum") else {
        return if REQUIRED_MINIMUM.contains(&gate_type) {
            Err(WardError::new(format!("'{key}' is required for {gate_type} checks")))
        } else {
            Ok(None)
        };
    };
    if !MINIMUM_TYPES.contains(&gate_type) {
        return Err(WardError::new(format!(
            "'{key}' is only supported for the stryker, stryker-net, mutation, mutmut, cargo-mutants, coverage, swift-coverage and android-coverage checks"
        )));
    }
    match value.as_integer().filter(|score| (0..=100).contains(score)) {
        Some(score) => Ok(Some(score)),
        None => Err(WardError::new(format!("'{key}' must be an integer from 0 to 100"))),
    }
}

/// The `minimums` table of a `cargo-mutants` check: package name to score. A package's minimum is never
/// below the check's own `minimum`, so no package is held to less than the rest.
fn package_minimums(at: &str, gate_type: &str, gate: &Table) -> Result<BTreeMap<String, i64>, WardError> {
    let key = format!("{at}.minimums");
    let Some(value) = gate.get("minimums") else { return Ok(BTreeMap::new()) };
    if gate_type != "cargo-mutants" {
        return Err(WardError::new(format!("'{key}' is only supported for the cargo-mutants check")));
    }
    let Value::Table(table) = value else { return Err(WardError::new(format!("'{key}' must be a table of package names and scores"))) };
    let floor = gate.get("minimum").and_then(Value::as_integer).unwrap_or(0);
    let mut minimums = BTreeMap::new();
    for (package, score) in table {
        match score.as_integer().filter(|score| (0..=100).contains(score)) {
            Some(score) if score >= floor => minimums.insert(package.clone(), score),
            Some(score) => return Err(WardError::new(format!("'{key}.{package}' is {score}, below the check's minimum of {floor}; a package minimum may only raise it"))),
            None => return Err(WardError::new(format!("'{key}.{package}' must be an integer from 0 to 100"))),
        };
    }
    log::debug!("event=package-minimums check={at} packages={}", minimums.len());
    Ok(minimums)
}

fn partial(at: &str, gate: &Table) -> Result<Option<PartialGateConfiguration>, WardError> {
    let Some(value) = gate.get("paths") else {
        return Ok(None);
    };
    let key = format!("{at}.paths");
    let Value::Table(table) = value else {
        return Err(WardError::new(format!("'{key}' must be a table")));
    };
    reject_unknown_partial_keys(&key, table)?;
    require(table, &key, "args", "match")?;
    require(table, &key, "command", "args")?;
    Ok(Some(PartialGateConfiguration {
        matches: strings(table, &key, "match")?,
        full: strings(table, &key, "full")?,
        args: strings(table, &key, "args")?,
        item: item(table, &key)?,
        separator: string(table, &key, "separator")?,
        command: strings(table, &key, "command")?,
    }))
}

/// Names the replacement of a renamed key, and rejects any other unknown key.
fn reject_unknown_partial_keys(key: &str, table: &Table) -> Result<(), WardError> {
    for name in table.keys() {
        match name.as_str() {
            "inputs" => return Err(WardError::new(format!("'{key}.inputs' was renamed; use '{key}.match'"))),
            "config" => return Err(WardError::new(format!("'{key}.config' was renamed; use '{key}.full'"))),
            other if !PARTIAL_KEYS.contains(&other) => {
                return Err(WardError::new(format!("'{key}.{other}' is not a supported key")));
            }
            _ => {}
        }
    }
    Ok(())
}

fn require(table: &Table, key: &str, name: &str, required: &str) -> Result<(), WardError> {
    if table.contains_key(name) && !table.contains_key(required) {
        return Err(WardError::new(format!("'{key}.{name}' requires '{key}.{required}'")));
    }
    Ok(())
}

/// An `item` without a placeholder would pass the same text for every edited path.
fn item(table: &Table, key: &str) -> Result<String, WardError> {
    let Some(item) = string(table, key, "item")? else {
        return Ok("{path}".to_owned());
    };
    if ["{path}", "{name}", "{package}"].iter().any(|placeholder| item.contains(placeholder)) {
        Ok(item)
    } else {
        Err(WardError::new(format!("'{key}.item' must contain {{path}}, {{name}} or {{package}}")))
    }
}

fn strings(table: &Table, key: &str, name: &str) -> Result<Vec<String>, WardError> {
    let Some(value) = table.get(name) else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(WardError::new(format!("'{key}.{name}' must be an array of strings")));
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| WardError::new(format!("'{key}.{name}' must contain only non-blank strings")))
        })
        .collect()
}

fn string(table: &Table, key: &str, name: &str) -> Result<Option<String>, WardError> {
    match table.get(name) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(WardError::new(format!("'{key}.{name}' must be a string"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(text: &str) -> Result<GateConfiguration, WardError> {
        let table: Table = text.parse().expect("toml");
        parse("g", &table)
    }

    fn error(text: &str) -> String {
        gate(text).unwrap_err().to_string()
    }

    #[test]
    fn a_command_check_gets_its_defaults_and_inferred_type() {
        let check = gate("command = \"pytest -q\"").unwrap();
        assert_eq!((check.gate_type.as_str(), check.enabled, check.command.clone(), check.profiles.clone()), ("pytest", true, vec!["pytest".to_owned(), "-q".to_owned()], vec!["default".to_owned()]));
        assert!(check.partial.is_none() && check.minimum.is_none());
    }

    #[test]
    fn uses_must_name_a_supported_type_and_may_leave_the_command_out_for_native_ones() {
        assert_eq!(gate("uses = \"ward\"").unwrap().command, Vec::<String>::new());
        assert_eq!(gate("uses = \"command\"\ncommand = [\"echo\"]").unwrap().gate_type, "command");
        assert!(error("uses = \"nope\"\ncommand = \"x\"").starts_with("'checks.g.uses' must be one of the supported types: [tests, compile,"));
        assert!(error("uses = 3\ncommand = \"x\"").starts_with("'checks.g.uses' must be one of"));
    }

    #[test]
    fn tsc_vitest_and_stryker_need_no_command_and_take_a_directory() {
        for kind in ["tsc", "vitest", "stryker"] {
            let check = gate(&format!("uses = \"{kind}\"\ndirectory = \"./apps/web/\"")).unwrap();
            assert_eq!((check.command.is_empty(), check.directory.as_deref()), (true, Some("apps/web")));
        }
        assert_eq!(gate("uses = \"coverage\"\nminimum = 80\ndirectory = \"apps\\\\web\"").unwrap().directory.as_deref(), Some("apps/web"));
        assert_eq!(gate("uses = \"tsc\"\ncommand = \"tsc -p x\"").unwrap().command, ["tsc", "-p", "x"]);
        assert_eq!(gate("uses = \"tsc\"").unwrap().directory, None);
    }

    #[test]
    fn a_directory_must_stay_below_the_root_and_belong_to_a_node_tool() {
        for bad in ["..", "a/../b", "/abs", "C:/x", ".", "", "a//b"] {
            assert!(error(&format!("uses = \"tsc\"\ndirectory = \"{bad}\"")).ends_with("which is not a project-relative directory below the root"), "{bad}");
        }
        assert_eq!(error("uses = \"tsc\"\ndirectory = 3"), "'checks.g.directory' must be a project-relative directory");
        assert_eq!(error("command = \"pytest\"\ndirectory = \"a\""), "'checks.g.directory' is only supported for the tsc, vitest, stryker and coverage checks");
    }

    #[test]
    fn a_check_named_vulnerabilities_without_a_command_is_native() {
        let table: Table = "".parse().unwrap();
        assert_eq!(parse("vulnerabilities", &table).unwrap().gate_type, "vulnerabilities");
        assert_eq!(parse("dependency-trust", &table).unwrap().gate_type, "dependency-trust");
        assert_eq!(error(""), "'checks.g.command' is required");
    }

    #[test]
    fn the_command_must_be_a_non_empty_string_or_array_of_strings() {
        assert_eq!(error("command = 3"), "'checks.g.command' must be a string or an array of strings");
        assert_eq!(error("command = [\"a\", 1]"), "'checks.g.command' array must contain only strings");
        assert_eq!(error("command = []"), "'checks.g.command' must not be empty");
        assert_eq!(error("command = [\" \"]"), "'checks.g.command' must not be empty");
        assert_eq!(error("command = \"echo 'a\""), "Unterminated quote in command: echo 'a");
    }

    #[test]
    fn a_cargo_mutants_check_takes_a_score_for_each_package_that_never_lowers_its_minimum() {
        let base = "uses = \"cargo-mutants\"\ncommand = \"cargo mutants\"\nminimum = 60\n[minimums]\n";
        let own = gate(&format!("{base}ward-analysis-engine = 75\nward-lang-jvm = 60")).unwrap().package_minimums;
        assert_eq!(own.into_iter().collect::<Vec<_>>(), vec![("ward-analysis-engine".to_owned(), 75), ("ward-lang-jvm".to_owned(), 60)]);
        assert_eq!(error(&format!("{base}a = 59")), "'checks.g.minimums.a' is 59, below the check's minimum of 60; a package minimum may only raise it");
        assert_eq!(error(&format!("{base}a = \"x\"")), "'checks.g.minimums.a' must be an integer from 0 to 100");
        assert_eq!(error("uses = \"mutmut\"\ncommand = \"x\"\n[minimums]\na = 80"), "'checks.g.minimums' is only supported for the cargo-mutants check");
    }

    #[test]
    fn openapi_checks_run_inside_ward_and_take_no_command() {
        assert_eq!(gate("uses = \"openapi-lint\"\nspec = \"a.yml\"").unwrap().command, Vec::<String>::new());
        assert_eq!(error("uses = \"openapi-lint\"\ncommand = \"x\"\nspec = \"a.yml\""), "'checks.g.command' is not allowed: openapi-lint runs Ward's own rules.");
        assert_eq!(error("uses = \"openapi-diff\"\ncommand = \"x\"\nspec = \"a.yml\""), "'checks.g.command' is not allowed: openapi-diff compares the spec with Ward's own rules.");
    }

    #[test]
    fn removed_keys_are_rejected() {
        assert!(error("command = \"x\"\npartial = {}").contains("'checks.g.partial' is no longer supported"));
        assert!(error("command = \"x\"\nroot = \".\"").contains("'checks.g.root' is no longer supported"));
    }

    #[test]
    fn enabled_and_profiles_are_validated() {
        assert!(!gate("command = \"x\"\nenabled = false").unwrap().enabled);
        assert_eq!(error("command = \"x\"\nenabled = 1"), "'checks.g.enabled' must be true or false");
        assert_eq!(gate("command = \"x\"\nprofiles = [\" ci \", \"ci\", \"edit\"]").unwrap().profiles, ["ci", "edit"]);
        assert_eq!(error("command = \"x\"\nprofiles = \"ci\""), "'checks.g.profiles' must be a non-empty array of non-blank strings");
        assert_eq!(error("command = \"x\"\nprofiles = []"), "'checks.g.profiles' must not be empty");
        assert_eq!(error("command = \"x\"\nprofiles = [\"\"]"), "'checks.g.profiles' must contain only non-blank strings");
    }

    #[test]
    fn minimum_is_a_score_for_the_types_that_have_one() {
        assert_eq!(gate("uses = \"mutmut\"\ncommand = \"x\"\nminimum = 60").unwrap().minimum, Some(60));
        assert_eq!(gate("uses = \"mutmut\"\ncommand = \"x\"").unwrap().minimum, None);
        assert_eq!(error("uses = \"coverage\""), "'checks.g.minimum' is required for coverage checks");
        assert_eq!(error("uses = \"mutmut\"\ncommand = \"x\"\nminimum = 101"), "'checks.g.minimum' must be an integer from 0 to 100");
        assert!(error("command = \"x\"\nminimum = 5").contains("is only supported for the stryker"));
    }

    #[test]
    fn the_paths_table_is_parsed_and_validated() {
        let check = gate("command = \"x\"\n[paths]\nmatch = [\"**/*.py\"]\nfull = [\"a.cfg\"]\nargs = [\"{paths}\"]\nitem = \"{name}\"\nseparator = \",\"\ncommand = [\"y\"]").unwrap();
        let partial = check.partial.unwrap();
        assert_eq!((partial.matches, partial.full, partial.args, partial.item, partial.separator, partial.command), (vec!["**/*.py".to_owned()], vec!["a.cfg".to_owned()], vec!["{paths}".to_owned()], "{name}".to_owned(), Some(",".to_owned()), vec!["y".to_owned()]));
        assert_eq!(gate("command = \"x\"\n[paths]\nmatch = []").unwrap().partial.unwrap().item, "{path}");
    }

    #[test]
    fn paths_errors_name_the_key() {
        let base = "command = \"x\"\n[paths]\n";
        assert_eq!(error("command = \"x\"\npaths = 1"), "'checks.g.paths' must be a table");
        assert_eq!(error(&format!("{base}inputs = []")), "'checks.g.paths.inputs' was renamed; use 'checks.g.paths.match'");
        assert_eq!(error(&format!("{base}config = []")), "'checks.g.paths.config' was renamed; use 'checks.g.paths.full'");
        assert_eq!(error(&format!("{base}other = 1")), "'checks.g.paths.other' is not a supported key");
        assert_eq!(error(&format!("{base}args = []")), "'checks.g.paths.args' requires 'checks.g.paths.match'");
        assert_eq!(error(&format!("{base}match = []\ncommand = [\"y\"]")), "'checks.g.paths.command' requires 'checks.g.paths.args'");
        assert_eq!(error(&format!("{base}item = \"x\"")), "'checks.g.paths.item' must contain {path}, {name} or {package}");
        assert_eq!(error(&format!("{base}match = \"x\"")), "'checks.g.paths.match' must be an array of strings");
        assert_eq!(error(&format!("{base}match = [\" \"]")), "'checks.g.paths.match' must contain only non-blank strings");
        assert_eq!(error(&format!("{base}separator = 1")), "'checks.g.paths.separator' must be a string");
    }
}

/// The type lists the parser keys its rules on name only defined gate types.
#[cfg(test)]
mod contract_tests {
    use super::*;

    #[test]
    fn every_type_list_of_the_parser_names_defined_gates() {
        for gate_type in COMMAND_LESS.iter().chain(&OPENAPI_TYPES).chain(&MINIMUM_TYPES).chain(&REQUIRED_MINIMUM) {
            assert!(gate_definitions::is_supported(gate_type), "the parser names undefined type {gate_type}");
        }
        for gate_type in REQUIRED_MINIMUM {
            assert!(MINIMUM_TYPES.contains(&gate_type), "{gate_type} requires a minimum it cannot have");
        }
    }
}
