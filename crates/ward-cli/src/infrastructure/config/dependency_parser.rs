//! The keys of a `license` check (`deny`, `allow`, `exceptions`, `scopes`, `unknown`), of a
//! `vulnerabilities` check (`minimum-severity`, `max-age-days`, `honor-suppressions`) and of a
//! `dependency-trust` check (`minimum-age-days`, `internal`).

use crate::domain::config::{DependencySettings, LicenseOptions, Resolve, TrustSettings, VulnerabilityOptions, WardError};
use toml::{Table, Value};
use ward_native_gates::domain::license::LicenseSettings;
use ward_native_gates::domain::vulnerability::severity::AdvisorySeverity;

const SCOPES: [&str; 4] = ["development", "provided", "runtime", "test"];
const SEVERITY: &str = "minimum-severity";
const AGE: &str = "max-age-days";
const RESOLVE: &str = "resolve";
const HONOR: &str = "honor-suppressions";
const MINIMUM_AGE: &str = "minimum-age-days";
const INTERNAL: &str = "internal";

pub fn parse(at: &str, gate_type: &str, gate: &Table, command: &[String]) -> Result<DependencySettings, WardError> {
    let mut settings = DependencySettings::default();
    if let Some(key) = [MINIMUM_AGE, INTERNAL].into_iter().find(|key| gate_type != "dependency-trust" && gate.contains_key(*key)) {
        return Err(WardError::new(format!("'{at}.{key}' is only supported for the dependency-trust check")));
    }
    if let Some(key) = [SEVERITY, AGE, RESOLVE].into_iter().find(|key| !["license", "vulnerabilities"].contains(&gate_type) && gate.contains_key(*key)) {
        return Err(WardError::new(format!("'{at}.{key}' is only supported for the vulnerabilities check")));
    }
    match gate_type {
        "license" => settings.license = license(at, gate, command)?,
        "vulnerabilities" => settings.vulnerabilities = vulnerabilities(at, gate)?,
        "dependency-trust" => settings.trust = trust(at, gate)?,
        _ => {}
    }
    Ok(settings)
}

fn license(at: &str, gate: &Table, command: &[String]) -> Result<LicenseOptions, WardError> {
    if !command.is_empty() {
        return Err(WardError::new(format!("'{at}.command' is not supported: the license gate is native and takes no command; remove it and set 'uses = \"license\"'")));
    }
    if gate.contains_key("deny") && gate.contains_key("allow") {
        return Err(WardError::new(format!("'{at}.deny' and '{at}.allow' cannot both be set; choose one")));
    }
    let defaults = LicenseOptions::default();
    let allow = gate.contains_key("allow");
    let listed = if allow {
        patterns(at, gate, "allow")?
    } else if gate.contains_key("deny") {
        patterns(at, gate, "deny")?
    } else {
        defaults.patterns
    };
    let exceptions = if gate.contains_key("exceptions") { patterns(at, gate, "exceptions")? } else { defaults.exceptions };
    Ok(LicenseOptions { allow, patterns: listed, exceptions, scopes: scopes(at, gate)?, unknown_fails: unknown_fails(at, gate)? })
}

fn patterns(at: &str, gate: &Table, name: &str) -> Result<Vec<String>, WardError> {
    let key = format!("{at}.{name}");
    let Some(items) = gate.get(name).and_then(Value::as_array) else {
        return Err(WardError::new(format!("'{key}' must be an array of SPDX license identifiers")));
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .filter(|text| LicenseSettings::valid_pattern(text))
                .map(str::to_owned)
                .ok_or_else(|| WardError::new(format!("'{key}' must contain only SPDX identifiers, optionally ending in '*'")))
        })
        .collect()
}

fn scopes(at: &str, gate: &Table) -> Result<Vec<String>, WardError> {
    let Some(value) = gate.get("scopes") else { return Ok(Vec::new()) };
    let key = format!("{at}.scopes");
    let valid = SCOPES.join(", ");
    let Some(items) = value.as_array() else {
        return Err(WardError::new(format!("'{key}' must be an array of scope names: [{valid}]")));
    };
    let mut found: Vec<String> = Vec::new();
    for item in items {
        let scope = item.as_str().filter(|text| SCOPES.contains(text)).ok_or_else(|| WardError::new(format!("'{key}' must contain only: [{valid}]")))?;
        if !found.iter().any(|known| known == scope) {
            found.push(scope.to_owned());
        }
    }
    Ok(found)
}

fn unknown_fails(at: &str, gate: &Table) -> Result<bool, WardError> {
    match gate.get("unknown") {
        None => Ok(true),
        Some(Value::String(text)) if text == "fail" => Ok(true),
        Some(Value::String(text)) if text == "warn" => Ok(false),
        Some(_) => Err(WardError::new(format!("'{at}.unknown' must be \"fail\" or \"warn\""))),
    }
}

fn vulnerabilities(at: &str, gate: &Table) -> Result<VulnerabilityOptions, WardError> {
    let defaults = VulnerabilityOptions::default();
    let minimum_severity = match gate.get(SEVERITY) {
        None => defaults.minimum_severity,
        Some(value) => value
            .as_str()
            .filter(|text| AdvisorySeverity::parse(text).is_some())
            .map(|text| text.trim().to_lowercase())
            .ok_or_else(|| WardError::new(format!("'{at}.{SEVERITY}' must be one of low, moderate, high and critical")))?,
    };
    let max_age_days = match gate.get(AGE) {
        None => defaults.max_age_days,
        Some(value) => value
            .as_integer()
            .and_then(|days| u32::try_from(days).ok())
            .filter(|days| *days >= 1)
            .ok_or_else(|| WardError::new(format!("'{at}.{AGE}' must be a positive whole number")))?,
    };
    let resolve = match gate.get(RESOLVE).map(Value::as_str) {
        None => defaults.resolve,
        Some(Some("build-tool")) => Resolve::BuildTool,
        Some(Some("lockfile-only")) => Resolve::LockfileOnly,
        Some(_) => return Err(WardError::new(format!("'{at}.{RESOLVE}' must be \"build-tool\" or \"lockfile-only\""))),
    };
    let honor_suppressions = match gate.get(HONOR) {
        None => defaults.honor_suppressions,
        Some(value) => value.as_bool().ok_or_else(|| WardError::new(format!("'{at}.{HONOR}' must be true or false")))?,
    };
    Ok(VulnerabilityOptions { minimum_severity, max_age_days, resolve, honor_suppressions })
}

fn trust(at: &str, gate: &Table) -> Result<TrustSettings, WardError> {
    let defaults = TrustSettings::default();
    let minimum_age_days = match gate.get(MINIMUM_AGE) {
        None => defaults.minimum_age_days,
        Some(value) => value
            .as_integer()
            .and_then(|days| u32::try_from(days).ok())
            .ok_or_else(|| WardError::new(format!("'{at}.{MINIMUM_AGE}' must be a whole number of days, 0 or more")))?,
    };
    let internal = match gate.get(INTERNAL) {
        None => defaults.internal,
        Some(Value::Array(names)) => names
            .iter()
            .map(|name| name.as_str().map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned))
            .collect::<Option<Vec<String>>>()
            .ok_or_else(|| WardError::new(format!("'{at}.{INTERNAL}' must contain only non-blank strings")))?,
        Some(_) => return Err(WardError::new(format!("'{at}.{INTERNAL}' must be an array of package names"))),
    };
    Ok(TrustSettings { minimum_age_days, internal })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        text.parse().expect("test TOML parses")
    }

    fn message(result: Result<DependencySettings, WardError>) -> String {
        result.expect_err("an error").0
    }

    #[test]
    fn a_license_check_without_keys_denies_the_gpl_family() {
        let settings = parse("checks.l", "license", &table(""), &[]).unwrap().license;
        assert_eq!(settings, LicenseOptions::default());
        assert!(!settings.allow && settings.unknown_fails);
    }

    #[test]
    fn a_license_policy_reads_lists_scopes_and_unknown() {
        let allow = parse("checks.l", "license", &table("allow = [\"MIT\", \"Apache-2.0\"]\nscopes = [\"runtime\", \"runtime\", \"test\"]\nunknown = \"warn\"\nexceptions = []"), &[]).unwrap().license;
        assert_eq!((allow.allow, allow.patterns, allow.scopes, allow.unknown_fails, allow.exceptions), (true, vec!["MIT".to_owned(), "Apache-2.0".to_owned()], vec!["runtime".to_owned(), "test".to_owned()], false, Vec::new()));
        let deny = parse("checks.l", "license", &table("deny = [\"LGPL-*\"]"), &[]).unwrap().license;
        assert_eq!((deny.allow, deny.patterns), (false, vec!["LGPL-*".to_owned()]));
    }

    #[test]
    fn license_mistakes_name_the_key() {
        let check = |text: &str, command: &[String]| message(parse("checks.l", "license", &table(text), command));
        assert!(check("", &["x".to_owned()]).contains("'checks.l.command' is not supported"));
        assert_eq!(check("deny = []\nallow = []", &[]), "'checks.l.deny' and 'checks.l.allow' cannot both be set; choose one");
        assert_eq!(check("deny = \"GPL\"", &[]), "'checks.l.deny' must be an array of SPDX license identifiers");
        assert_eq!(check("allow = [\"not valid\"]", &[]), "'checks.l.allow' must contain only SPDX identifiers, optionally ending in '*'");
        assert_eq!(check("allow = [3]", &[]), "'checks.l.allow' must contain only SPDX identifiers, optionally ending in '*'");
        assert_eq!(check("scopes = \"runtime\"", &[]), "'checks.l.scopes' must be an array of scope names: [development, provided, runtime, test]");
        assert_eq!(check("scopes = [\"all\"]", &[]), "'checks.l.scopes' must contain only: [development, provided, runtime, test]");
        assert_eq!(check("unknown = \"ignore\"", &[]), "'checks.l.unknown' must be \"fail\" or \"warn\"");
    }

    #[test]
    fn vulnerability_options_have_defaults_and_validate() {
        assert_eq!(parse("checks.v", "vulnerabilities", &table(""), &[]).unwrap().vulnerabilities, VulnerabilityOptions::default());
        let set = parse("checks.v", "vulnerabilities", &table("minimum-severity = \" High \"\nmax-age-days = 3"), &[]).unwrap().vulnerabilities;
        assert_eq!((set.minimum_severity.as_str(), set.max_age_days), ("high", 3));
        let check = |text: &str| message(parse("checks.v", "vulnerabilities", &table(text), &[]));
        assert_eq!(check("minimum-severity = \"huge\""), "'checks.v.minimum-severity' must be one of low, moderate, high and critical");
        assert_eq!(check("max-age-days = 0"), "'checks.v.max-age-days' must be a positive whole number");
        assert_eq!(check("max-age-days = \"x\""), "'checks.v.max-age-days' must be a positive whole number");
        assert_eq!(check("resolve = \"lockfile\""), "'checks.v.resolve' must be \"build-tool\" or \"lockfile-only\"");
        assert_eq!(check("resolve = 1"), "'checks.v.resolve' must be \"build-tool\" or \"lockfile-only\"");
        let resolve = |text: &str| parse("checks.v", "vulnerabilities", &table(text), &[]).unwrap().vulnerabilities.resolve;
        assert_eq!((resolve("resolve = \"lockfile-only\""), resolve("resolve = \"build-tool\"")), (Resolve::LockfileOnly, Resolve::BuildTool));
    }

    #[test]
    fn the_vulnerabilities_check_honors_the_projects_suppressions_unless_turned_off() {
        let honored = |text: &str| parse("checks.v", "vulnerabilities", &table(text), &[]).unwrap().vulnerabilities.honor_suppressions;
        assert!(honored(""));
        assert!(!honored("honor-suppressions = false"));
        assert_eq!(message(parse("checks.v", "vulnerabilities", &table("honor-suppressions = 1"), &[])), "'checks.v.honor-suppressions' must be true or false");
    }

    #[test]
    fn the_vulnerability_keys_are_refused_on_other_checks() {
        assert_eq!(message(parse("checks.w", "ward", &table("max-age-days = 3"), &[])), "'checks.w.max-age-days' is only supported for the vulnerabilities check");
        assert_eq!(message(parse("checks.w", "ward", &table("resolve = \"lockfile-only\""), &[])), "'checks.w.resolve' is only supported for the vulnerabilities check");
        assert_eq!(message(parse("checks.w", "ward", &table("minimum-severity = \"low\""), &[])), "'checks.w.minimum-severity' is only supported for the vulnerabilities check");
        assert_eq!(parse("checks.w", "ward", &table(""), &[]).unwrap(), DependencySettings::default());
    }

    #[test]
    fn dependency_trust_options_have_defaults_and_validate() {
        let trust = |text: &str| parse("checks.t", "dependency-trust", &table(text), &[]).unwrap().trust;
        assert_eq!(trust(""), TrustSettings { minimum_age_days: 2, internal: Vec::new() });
        assert_eq!(trust("minimum-age-days = 0\ninternal = [\"@company/*\", \" corp-tools \"]"), TrustSettings { minimum_age_days: 0, internal: vec!["@company/*".to_owned(), "corp-tools".to_owned()] });
        let check = |text: &str| message(parse("checks.t", "dependency-trust", &table(text), &[]));
        for wrong in ["-1", "\"2\"", "1.5", "4294967296"] {
            assert_eq!(check(&format!("minimum-age-days = {wrong}")), "'checks.t.minimum-age-days' must be a whole number of days, 0 or more");
        }
        assert_eq!(check("internal = \"a\""), "'checks.t.internal' must be an array of package names");
        assert_eq!(check("internal = [\" \"]"), "'checks.t.internal' must contain only non-blank strings");
        assert_eq!(check("max-age-days = 3"), "'checks.t.max-age-days' is only supported for the vulnerabilities check");
        assert_eq!(message(parse("checks.v", "vulnerabilities", &table("minimum-age-days = 3"), &[])), "'checks.v.minimum-age-days' is only supported for the dependency-trust check");
        assert_eq!(message(parse("checks.w", "ward", &table("internal = []"), &[])), "'checks.w.internal' is only supported for the dependency-trust check");
    }
}
