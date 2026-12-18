//! Puts configured option values into a rule body.
use super::{OptionValue, RuleDefinition, RuleOption};
use ward_analysis_api::domain::error::InvalidArgument;

const PAIR_SEPARATOR: char = ';';

/// `rule` with the values of `values`, keyed by option name, in its body.
///
/// A value overrides the
/// body key its option names; a body of several lines is TOML and its `key = ...` line is replaced,
/// a one-line body is `key=value` pairs separated by `;`. A key the body lacks is added at the end.
///
/// # Errors
/// Fails when a name is not a declared option, or a text value cannot be written in a one-line
/// body.
pub fn apply_options(
    rule: &RuleDefinition,
    values: &[(String, OptionValue)],
) -> Result<RuleDefinition, InvalidArgument> {
    let mut body = rule.body().to_owned();
    for (name, value) in values {
        let option = declared(rule, name)?;
        body = substitute(&body, option.parameter(), value)?;
    }
    Ok(rule.clone().with_body(body))
}

fn declared<'a>(rule: &'a RuleDefinition, name: &str) -> Result<&'a RuleOption, InvalidArgument> {
    rule.option(name)
        .ok_or_else(|| InvalidArgument::new(format!("unknown option '{name}' of {}", rule.id())))
}

fn substitute(body: &str, key: &str, value: &OptionValue) -> Result<String, InvalidArgument> {
    if body.contains('\n') {
        Ok(toml_body(body, key, value))
    } else {
        pair_body(body, key, value)
    }
}

/// Whether `line` is `key`, blanks, then `=`.
fn sets(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with('='))
}

fn toml_body(body: &str, key: &str, value: &OptionValue) -> String {
    let line = format!("{key} = {}", toml(value));
    if !body.split('\n').any(|l| sets(l, key)) {
        return format!("{}\n{line}\n", body.trim_end());
    }
    let mut replaced = false;
    let lines: Vec<String> = body
        .split('\n')
        .map(|l| {
            if replaced || !sets(l, key) {
                return l.to_owned();
            }
            replaced = true;
            let carriage = if l.ends_with('\r') { "\r" } else { "" };
            format!("{line}{carriage}")
        })
        .collect();
    lines.join("\n")
}

fn pair_body(body: &str, key: &str, value: &OptionValue) -> Result<String, InvalidArgument> {
    let text = plain(value);
    if text.contains(PAIR_SEPARATOR) {
        return Err(InvalidArgument::new(format!(
            "the value of '{key}' must not contain ';'"
        )));
    }
    let pair = format!("{key}={text}");
    let prefix = format!("{key}=");
    let mut pairs: Vec<String> = if body.trim().is_empty() {
        Vec::new()
    } else {
        body.split(PAIR_SEPARATOR)
            .map(|p| p.trim().to_owned())
            .collect()
    };
    let mut replaced = false;
    for existing in &mut pairs {
        if existing.starts_with(&prefix) {
            existing.clone_from(&pair);
            replaced = true;
        }
    }
    if !replaced {
        pairs.push(pair);
    }
    Ok(pairs.join("; "))
}

fn plain(value: &OptionValue) -> String {
    match value {
        OptionValue::List(items) => items
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(","),
        other => other.to_string(),
    }
}

fn toml(value: &OptionValue) -> String {
    match value {
        OptionValue::List(items) => {
            format!(
                "[{}]",
                items.iter().map(toml).collect::<Vec<_>>().join(", ")
            )
        }
        OptionValue::Table(entries) => format!(
            "{{ {} }}",
            entries.iter().map(|(key, value)| format!("{key} = {}", toml(value))).collect::<Vec<_>>().join(", ")
        ),
        OptionValue::Text(text) => format!(
            "\"{}\"",
            text.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
        ),
        other => other.to_string(),
    }
}
