//! Reads an analysis rule file: TOML with one `[[rules]]` table per rule.
use super::metadata;
use crate::domain::language;
use crate::domain::rule::{RuleCapability, RuleConfigurationError, RuleDefinition};
use toml::{Table, Value};
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity};

/// The reader of rule files.
#[derive(Debug, Clone, Copy)]
pub struct RuleFile;

/// The error of a file that cannot be used, naming it.
fn problem(resource: &str, detail: &str) -> RuleConfigurationError {
    RuleConfigurationError::new(format!(
        "Analysis rule file '{resource}' cannot be used: {detail}. Its rules are skipped."
    ))
}

impl RuleFile {
    /// The rules of the file `resource`, whose text is `text`.
    ///
    /// # Errors
    /// Fails, naming the file, when it is not valid TOML or holds an unusable rule.
    pub fn read(resource: &str, text: &str) -> Result<Vec<RuleDefinition>, RuleConfigurationError> {
        let toml: Table = text
            .parse()
            .map_err(|_| problem(resource, "it is not valid TOML"))?;
        match toml.get("rules") {
            None => Ok(Vec::new()),
            Some(Value::Array(rows)) => rows.iter().map(|row| rule(resource, row)).collect(),
            Some(_) => Err(problem(
                resource,
                "every entry under [[rules]] must be a table",
            )),
        }
    }
}

fn rule(resource: &str, row: &Value) -> Result<RuleDefinition, RuleConfigurationError> {
    let Value::Table(table) = row else {
        return Err(problem(
            resource,
            "every entry under [[rules]] must be a table",
        ));
    };
    let languages = languages(resource, table)?;
    let capability = constant(resource, table, "capability", RuleCapability::by_key)?;
    let severity = constant(resource, table, "severity", severity)?;
    let metadata_problem = |detail: String| problem(resource, &detail);
    let definition = RuleDefinition::new(
        &text(resource, table, "id")?,
        languages,
        capability,
        severity,
        text(resource, table, "body")?,
    )
    .map_err(|error| problem(resource, &error.to_string()))?;
    let (min_target, max_target) = match definition.languages().iter().next() {
        Some(language) => (
            metadata::min_target_version(table, *language).map_err(metadata_problem)?,
            metadata::max_target_version(table, *language).map_err(metadata_problem)?,
        ),
        None => (0, 0),
    };
    Ok(definition
        .with_min_target_version(min_target)
        .with_max_target_version(max_target)
        .with_reads_types(table.get("reads-types").and_then(Value::as_bool).unwrap_or(false))
        .with_preset_since(metadata::preset_since(table).map_err(metadata_problem)?)
        .with_metadata(
            &metadata::category(table).map_err(metadata_problem)?,
            metadata::presets(table).map_err(metadata_problem)?,
            metadata::options(table).map_err(metadata_problem)?,
        ))
}

fn severity(key: &str) -> Option<AnalysisSeverity> {
    match key.to_ascii_uppercase().as_str() {
        "ERROR" => Some(AnalysisSeverity::Error),
        "WARNING" => Some(AnalysisSeverity::Warning),
        "NOTE" => Some(AnalysisSeverity::Note),
        _ => None,
    }
}

/// A table names either a `language` or the `text` scope, never both or neither.
fn languages(
    resource: &str,
    table: &Table,
) -> Result<Vec<AnalysisLanguage>, RuleConfigurationError> {
    match (table.contains_key("language"), table.contains_key("scope")) {
        (true, false) => Ok(vec![constant(
            resource,
            table,
            "language",
            language::by_key,
        )?]),
        (false, true) if table.get("scope").and_then(Value::as_str) == Some("text") => {
            Ok(Vec::new())
        }
        (false, true) => Err(problem(resource, "'scope' must be \"text\"")),
        _ => Err(problem(
            resource,
            "a rule must name either 'language' or scope = \"text\", not both or neither",
        )),
    }
}

fn text(resource: &str, table: &Table, key: &str) -> Result<String, RuleConfigurationError> {
    table
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| problem(resource, &format!("'{key}' must be a string")))
}

fn constant<T>(
    resource: &str,
    table: &Table,
    key: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<T, RuleConfigurationError> {
    let value = text(resource, table, key)?;
    parse(&value).ok_or_else(|| {
        problem(
            resource,
            &format!("'{key}' value '{value}' is not supported"),
        )
    })
}
