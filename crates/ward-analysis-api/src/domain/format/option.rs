//! Formatting options and the result of a formatter.

use crate::domain::error::InvalidArgument;
use crate::domain::ir::AnalysisLanguage;
use std::collections::BTreeMap;

/// The type of an option value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatOptionType {
    /// A whole number.
    Integer,
    /// `true` or `false`.
    Boolean,
    /// Any text.
    Text,
}

impl FormatOptionType {
    fn accepts(self, value: &str) -> bool {
        match self {
            Self::Integer => value.parse::<i32>().is_ok(),
            Self::Boolean => value == "true" || value == "false",
            Self::Text => true,
        }
    }
}

/// An option a formatter declares: its key, type, default and the values it allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatOption {
    key: String,
    option_type: FormatOptionType,
    default_value: String,
    allowed_values: Vec<String>,
}

impl FormatOption {
    /// An option, or the rule it breaks.
    ///
    /// # Errors
    /// Fails when the default value is not one the option accepts.
    pub fn new(
        key: impl Into<String>,
        option_type: FormatOptionType,
        default_value: impl Into<String>,
        allowed_values: Vec<String>,
    ) -> Result<Self, InvalidArgument> {
        let option = Self {
            key: key.into(),
            option_type,
            default_value: default_value.into(),
            allowed_values,
        };
        if !option.accepts(&option.default_value) {
            return Err(InvalidArgument::new(format!(
                "default value of {} is not accepted",
                option.key
            )));
        }
        Ok(option)
    }

    /// The key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The type of the value.
    #[must_use]
    pub const fn option_type(&self) -> FormatOptionType {
        self.option_type
    }

    /// The value used when the project sets none.
    #[must_use]
    pub fn default_value(&self) -> &str {
        &self.default_value
    }

    /// The values the option allows, empty when any value of its type does.
    #[must_use]
    pub fn allowed_values(&self) -> &[String] {
        &self.allowed_values
    }

    /// Whether `value` has the type of the option and is one of the allowed values.
    #[must_use]
    pub fn accepts(&self, value: &str) -> bool {
        self.option_type.accepts(value)
            && (self.allowed_values.is_empty() || self.allowed_values.iter().any(|v| v == value))
    }
}

/// The option values a formatter runs with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormatOptions {
    values: BTreeMap<String, String>,
}

impl FormatOptions {
    /// Options from key and value pairs.
    #[must_use]
    pub const fn new(values: BTreeMap<String, String>) -> Self {
        Self { values }
    }

    /// The default of every declared option.
    #[must_use]
    pub fn defaults(declared: &[FormatOption]) -> Self {
        Self::new(
            declared
                .iter()
                .map(|option| (option.key.clone(), option.default_value.clone()))
                .collect(),
        )
    }

    /// The value of `key`.
    ///
    /// # Errors
    /// Fails when no option has the key.
    pub fn get(&self, key: &str) -> Result<&str, InvalidArgument> {
        self.values
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| InvalidArgument::new(format!("no formatting option {key}")))
    }

    /// The value of `key` as a number.
    ///
    /// # Errors
    /// Fails when no option has the key or its value is not a whole number.
    pub fn integer(&self, key: &str) -> Result<i32, InvalidArgument> {
        self.get(key)?
            .parse()
            .map_err(|_| InvalidArgument::new(format!("formatting option {key} is not a number")))
    }
}

/// What a formatter did with a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormatResult {
    /// The formatted text, which differs from the source.
    Formatted(String),
    /// The source is already formatted.
    Unchanged,
    /// The formatter did not touch the file.
    Refused {
        /// Why.
        reason: String,
        /// The line that caused it.
        line: usize,
    },
}

/// Formats the source of one language.
pub trait SourceFormatter {
    /// The language it formats.
    fn language(&self) -> AnalysisLanguage;

    /// The options it declares.
    fn options(&self) -> Vec<FormatOption>;

    /// Formats `source`.
    fn format(&self, source: &str, options: &FormatOptions) -> FormatResult;
}
