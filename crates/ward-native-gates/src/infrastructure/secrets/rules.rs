//! Reads `secrets.toml` (a `[[rules]]` table per rule whose `body` is TOML of its own) and
//! `secrets-allowlist.toml`, which Ward bundles.

use crate::domain::gate::Severity;
use crate::domain::secrets::{Allowlist, SecretRule, Target};
use ward_analysis_engine::application::rule::RuleFile;
use ward_analysis_engine::domain::rule::RuleDefinition;
use toml::{Table, Value};
use ward_analysis_engine::domain::regex::JavaRegex;

const RULES: &str = include_str!("../../../resources/secrets/secrets.toml");
const ALLOWLIST: &str = include_str!("../../../resources/secrets/secrets-allowlist.toml");
const KEYS: [&str; 11] = ["check", "description", "message", "regex", "path", "keywords", "entropy", "secret-group", "span", "allowlists", "allowlist"];
const ALLOWLIST_KEYS: [&str; 5] = ["paths", "regexes", "stopwords", "regex-target", "condition"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFileError(pub String);

fn fail<T>(message: impl Into<String>) -> Result<T, RuleFileError> {
    Err(RuleFileError(message.into()))
}

fn regex(text: &str, key: &str) -> Result<JavaRegex, RuleFileError> {
    JavaRegex::new(text).or_else(|_| fail(format!("'{key}' is not a valid regular expression")))
}

fn strings(table: &Table, key: &str) -> Result<Vec<String>, RuleFileError> {
    match table.get(key) {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items.iter().map(|item| item.as_str().map(str::to_owned).ok_or_else(|| RuleFileError(format!("'{key}' must hold strings")))).collect(),
        Some(_) => fail(format!("'{key}' must be an array")),
    }
}

fn patterns(table: &Table, key: &str) -> Result<Vec<JavaRegex>, RuleFileError> {
    strings(table, key)?.iter().map(|text| regex(text, key)).collect()
}

fn one_of<'a>(table: &'a Table, key: &str, fallback: &'a str, allowed: &[&str]) -> Result<&'a str, RuleFileError> {
    let value = table.get(key).map_or(Some(fallback), Value::as_str);
    match value.filter(|value| allowed.contains(value)) {
        Some(value) => Ok(value),
        None => fail(format!("'{key}' must be one of {}", allowed.join(", "))),
    }
}

fn unknown_keys(table: &Table, known: &[&str], prefix: &str) -> Result<(), RuleFileError> {
    match table.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => fail(format!("'{prefix}{key}' is not a known key")),
        None => Ok(()),
    }
}

fn allowlist(table: &Table) -> Result<Allowlist, RuleFileError> {
    unknown_keys(table, &ALLOWLIST_KEYS, "allowlists.")?;
    let target = match one_of(table, "regex-target", "secret", &["secret", "match", "line"])? {
        "match" => Target::Match,
        "line" => Target::Line,
        _ => Target::Secret,
    };
    let all = one_of(table, "condition", "or", &["or", "and"])? == "and";
    Ok(Allowlist::new(patterns(table, "paths")?, patterns(table, "regexes")?, &strings(table, "stopwords")?, target, all))
}

/// The default allowlist every rule that names `allowlist = "default"` is subject to.
///
/// # Errors
/// Fails when the bundled file is not valid.
pub fn bundled_allowlist() -> Result<Allowlist, RuleFileError> {
    let table: Table = ALLOWLIST.parse().or_else(|error: toml::de::Error| fail(format!("secrets-allowlist.toml: {error}")))?;
    Ok(Allowlist::new(patterns(&table, "paths")?, patterns(&table, "regexes")?, &strings(&table, "stopwords")?, Target::Secret, false))
}

fn entropy(body: &Table) -> Result<Option<f64>, RuleFileError> {
    let number = match body.get("entropy") {
        None => return Ok(None),
        Some(Value::Float(value)) => *value,
        Some(Value::Integer(value)) => *value as f64,
        Some(_) => return fail("'entropy' must be a number, 0 or more"),
    };
    if number < 0.0 { fail("'entropy' must be a number, 0 or more") } else { Ok(Some(number)) }
}

fn rule(id: &str, body: &Table) -> Result<(SecretRule, bool), RuleFileError> {
    unknown_keys(body, &KEYS, "")?;
    let text = |key: &str| body.get(key).and_then(Value::as_str).map(str::to_owned);
    let rule = SecretRule {
        id: id.to_owned(),
        regex: text("regex").map(|source| regex(&source, "regex")).transpose()?,
        path: text("path").map(|source| regex(&source, "path")).transpose()?,
        keywords: strings(body, "keywords")?.iter().map(|word| word.to_lowercase()).collect(),
        entropy: entropy(body)?,
        secret_group: usize::try_from(body.get("secret-group").and_then(Value::as_integer).unwrap_or(0)).or_else(|_| fail("'secret-group' must not be negative"))?,
        multiline: one_of(body, "span", "line", &["line", "text"])? == "text",
        allowlists: match body.get("allowlists") {
            Some(Value::Array(items)) => items.iter().map(|item| item.as_table().ok_or_else(|| RuleFileError("'allowlists' must hold tables".to_owned())).and_then(allowlist)).collect::<Result<_, _>>()?,
            _ => Vec::new(),
        },
        message: text("message").map_or_else(|| fail("'message' is required"), Ok)?,
        severity: Severity::Error,
    };
    if rule.regex.is_none() && rule.path.is_none() {
        return fail("a secret rule needs a regex or a path");
    }
    Ok((rule, body.get("allowlist").and_then(Value::as_str) == Some("default")))
}

/// The rules of a `secrets.toml`, each with whether it names the default allowlist.
///
/// # Errors
/// Fails with the id of the first rule that is not valid.
pub fn parse_rules(source: &str) -> Result<Vec<(SecretRule, bool)>, RuleFileError> {
    let file: Table = source.parse().or_else(|error: toml::de::Error| fail(format!("secrets.toml: {error}")))?;
    let Some(Value::Array(rules)) = file.get("rules") else { return Ok(Vec::new()) };
    rules.iter().map(|entry| entry.as_table().map_or_else(|| fail("a rule must be a table"), parsed)).collect()
}

fn parsed(entry: &Table) -> Result<(SecretRule, bool), RuleFileError> {
    let id = entry.get("id").and_then(Value::as_str).unwrap_or_default();
    let body: Table = entry.get("body").and_then(Value::as_str).unwrap_or_default().parse().or_else(|error: toml::de::Error| fail(format!("{id}: {error}")))?;
    rule(id, &body).map_err(|RuleFileError(message)| RuleFileError(format!("{id}: {message}")))
}

/// The bundled rules as engine definitions, which `ward-rules.toml` selects and tunes.
///
/// # Errors
/// Fails when the bundled file is not valid.
pub fn bundled_definitions() -> Result<Vec<RuleDefinition>, RuleFileError> {
    RuleFile::read("secrets.toml", RULES).map_err(|error| RuleFileError(error.to_string()))
}

/// The secret rule a definition describes, with the options and severity configuration gave it.
///
/// # Errors
/// Fails when the body of the definition is not a valid secret rule.
pub fn rule_of(definition: &RuleDefinition) -> Result<SecretRule, RuleFileError> {
    let body: Table = definition.body().parse().or_else(|error: toml::de::Error| fail(format!("{}: {error}", definition.id())))?;
    let (mut rule, _) = rule(definition.id(), &body).map_err(|RuleFileError(message)| RuleFileError(format!("{}: {message}", definition.id())))?;
    rule.severity = match definition.severity_key() {
        "warning" => Severity::Warning,
        "note" => Severity::Note,
        _ => Severity::Error,
    };
    Ok(rule)
}

/// Every bundled rule with the default allowlist applied.
///
/// # Errors
/// Fails when a bundled file is not valid.
pub fn bundled_rules() -> Result<(Vec<SecretRule>, Vec<Allowlist>), RuleFileError> {
    let rules = parse_rules(RULES)?.into_iter().map(|(rule, _)| rule).collect();
    Ok((rules, vec![bundled_allowlist()?]))
}
