//! The modifier table each language module ships as `rules/modifiers/<language>.toml`.
use crate::domain::check::ModifierTable;
use crate::domain::rule::RuleConfigurationError;
use std::collections::{BTreeMap, BTreeSet};
use toml::{Table, Value};
use ward_analysis_api::domain::ir::AnalysisLanguage;

/// Gives the modifier table of a language; a language without one has none.
pub trait ModifierTables: Send + Sync {
    /// The table of `language`.
    fn for_language(&self, language: AnalysisLanguage) -> ModifierTable;
}

/// A source with no table for any language.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoModifierTables;

impl ModifierTables for NoModifierTables {
    fn for_language(&self, _language: AnalysisLanguage) -> ModifierTable {
        ModifierTable::none()
    }
}

/// Reads a table: `kinds`, the node kinds that hold modifiers, and a `[texts]` table from modifier
/// name to token texts.
///
/// # Errors
/// Fails when the file is not valid TOML or `kinds` and the texts are not lists of strings.
pub fn parse_modifier_table(
    resource: &str,
    text: &str,
) -> Result<ModifierTable, RuleConfigurationError> {
    let toml: Table = text.parse().map_err(|_| {
        RuleConfigurationError::new(format!("the modifier table {resource} is not valid TOML"))
    })?;
    let kinds = string_set(toml.get("kinds"), "kinds")?;
    let mut texts = BTreeMap::new();
    if let Some(Value::Table(table)) = toml.get("texts") {
        for (name, value) in table {
            texts.insert(name.clone(), string_set(Some(value), name)?);
        }
    }
    Ok(ModifierTable::new(kinds, texts))
}

fn string_set(
    value: Option<&Value>,
    key: &str,
) -> Result<BTreeSet<String>, RuleConfigurationError> {
    let Some(Value::Array(items)) = value else {
        return Err(RuleConfigurationError::new(format!(
            "'{key}' must be a list of strings"
        )));
    };
    items
        .iter()
        .map(|item| {
            item.as_str().map(str::to_owned).ok_or_else(|| {
                RuleConfigurationError::new(format!("'{key}' must hold only strings"))
            })
        })
        .collect()
}
