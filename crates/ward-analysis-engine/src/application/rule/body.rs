//! Typed reads of the parameters of a rule body.
use crate::domain::regex::Patterns;
use std::sync::Arc;
use crate::domain::rule::RuleConfigurationError;
use std::collections::{BTreeMap, BTreeSet};
use toml::{Table, Value};

/// Why a parameter of a rule body cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyError {
    /// A rule configuration problem, reported as it is.
    Configuration(RuleConfigurationError),
    /// A value that is not allowed; the check name is added in front.
    Invalid(String),
    /// A parameter of the wrong TOML type.
    WrongType,
}

impl BodyError {
    /// The error a rule file reports for the check `name`.
    #[must_use]
    pub fn for_check(self, name: &str) -> RuleConfigurationError {
        match self {
            Self::Configuration(error) => error,
            Self::Invalid(reason) => {
                RuleConfigurationError::new(format!("check '{name}' cannot be used: {reason}"))
            }
            Self::WrongType => RuleConfigurationError::new(format!(
                "check '{name}' has a parameter of the wrong type"
            )),
        }
    }

    fn missing(message: String) -> Self {
        Self::Configuration(RuleConfigurationError::new(message))
    }
}

/// The parsed TOML of a rule body.
#[derive(Debug, Clone)]
pub struct RuleBody {
    table: Table,
    /// Where the regexes of the rule are shared from; none compiles each for itself.
    patterns: Option<Arc<Patterns>>,
}

// Reading a body from its table and checking its keys.
impl RuleBody {
    /// Parses a rule body.
    ///
    /// # Errors
    /// Fails when the body is not valid TOML.
    pub fn parse(body: &str) -> Result<Self, RuleConfigurationError> {
        body.parse::<Table>()
            .map(|table| Self { table, patterns: None })
            .map_err(|_| RuleConfigurationError::new("the rule body is not valid TOML"))
    }

    /// Shares the regexes of the rule through `patterns`.
    pub fn share(&mut self, patterns: Arc<Patterns>) {
        self.patterns = Some(patterns);
    }

    /// Where the regexes of the rule are shared from, when they are.
    #[must_use]
    pub fn patterns(&self) -> Option<&Patterns> {
        self.patterns.as_deref()
    }

    /// Removes `key` and tells whether it was set to `true`; a body that is not boolean keeps it.
    pub fn take_flag(&mut self, key: &str) -> bool {
        match self.table.get(key) {
            Some(Value::Boolean(value)) => {
                let value = *value;
                self.table.remove(key);
                value
            }
            _ => false,
        }
    }

    /// Removes `key` and returns its value when it is a string; a body that is not a string keeps it.
    pub fn take_string(&mut self, key: &str) -> Option<String> {
        match self.table.get(key) {
            Some(Value::String(value)) => {
                let value = value.clone();
                self.table.remove(key);
                Some(value)
            }
            _ => None,
        }
    }

    /// The keys the body sets.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.table.keys().map(String::as_str)
    }

    /// Whether the body sets `key`.
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.table.contains_key(key)
    }
}

// Scalar options.
impl RuleBody {
    /// A required string.
    ///
    /// # Errors
    /// Fails when the key is missing or is not a string.
    pub fn required(&self, key: &str) -> Result<String, BodyError> {
        match self.table.get(key) {
            Some(Value::String(text)) => Ok(text.clone()),
            _ => Err(BodyError::missing(format!("'{key}' must be a string"))),
        }
    }

    /// A string, or `None` when the key is absent.
    ///
    /// # Errors
    /// Fails when the value is not a string.
    pub fn string(&self, key: &str) -> Result<Option<String>, BodyError> {
        match self.table.get(key) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(BodyError::WrongType),
        }
    }

    /// A string, or `fallback` when the key is absent.
    ///
    /// # Errors
    /// Fails when the value is not a string.
    pub fn string_or(&self, key: &str, fallback: &str) -> Result<String, BodyError> {
        Ok(self.string(key)?.unwrap_or_else(|| fallback.to_owned()))
    }

    /// A required whole number that is not negative.
    ///
    /// # Errors
    /// Fails when the key is missing, is not an integer, or is negative or too large.
    pub fn integer(&self, key: &str) -> Result<usize, BodyError> {
        match self.table.get(key) {
            Some(Value::Integer(value)) => usize::try_from(*value)
                .map_err(|_| BodyError::missing(format!("'{key}' is out of range"))),
            _ => Err(BodyError::missing(format!("'{key}' must be an integer"))),
        }
    }

    /// A whole number, or `fallback` when the key is absent.
    ///
    /// # Errors
    /// Fails when the value is not a usable integer.
    pub fn integer_or(&self, key: &str, fallback: usize) -> Result<usize, BodyError> {
        if self.contains(key) {
            self.integer(key)
        } else {
            Ok(fallback)
        }
    }

    /// A boolean, or `fallback` when the key is absent.
    ///
    /// # Errors
    /// Fails when the value is not a boolean.
    pub fn boolean_or(&self, key: &str, fallback: bool) -> Result<bool, BodyError> {
        match self.table.get(key) {
            None => Ok(fallback),
            Some(Value::Boolean(value)) => Ok(*value),
            Some(_) => Err(BodyError::WrongType),
        }
    }
}

// List and table options.
impl RuleBody {
    /// A required list of strings as a set.
    ///
    /// # Errors
    /// Fails when the key is missing or is not a list of strings.
    pub fn strings(&self, key: &str) -> Result<BTreeSet<String>, BodyError> {
        if self.contains(key) {
            self.optional_strings(key)
        } else {
            Err(BodyError::missing(format!(
                "'{key}' must be a list of strings"
            )))
        }
    }

    /// A required list of strings, in the order the body gives them.
    ///
    /// # Errors
    /// Fails when the key is missing or is not a list of strings.
    pub fn string_list(&self, key: &str) -> Result<Vec<String>, BodyError> {
        match self.table.get(key) {
            Some(Value::Array(items)) => items.iter().map(|item| strings_item(key, item)).collect(),
            _ => Err(BodyError::missing(format!(
                "'{key}' must be a list of strings"
            ))),
        }
    }

    /// A table of strings, empty when the key is absent.
    ///
    /// # Errors
    /// Fails when the value is not a table of strings.
    pub fn string_map(&self, key: &str) -> Result<BTreeMap<String, String>, BodyError> {
        match self.table.get(key) {
            None => Ok(BTreeMap::new()),
            Some(Value::Table(entries)) => entries
                .iter()
                .map(|(name, item)| strings_item(key, item).map(|text| (name.clone(), text)))
                .collect(),
            Some(_) => Err(BodyError::missing(format!(
                "'{key}' must be a table of strings"
            ))),
        }
    }

    /// A list of tables, empty when the key is absent; each table maps a key to its strings (one for
    /// a text, several for a list of texts).
    ///
    /// # Errors
    /// Fails when the value is not a list of tables of strings or lists of strings.
    pub fn string_tables(&self, key: &str) -> Result<Vec<BTreeMap<String, Vec<String>>>, BodyError> {
        let wrong = || BodyError::missing(format!("'{key}' must be a list of tables of strings"));
        let items = match self.table.get(key) {
            None => return Ok(Vec::new()),
            Some(Value::Array(items)) => items,
            Some(_) => return Err(wrong()),
        };
        items
            .iter()
            .map(|item| {
                let Value::Table(entries) = item else { return Err(wrong()) };
                entries
                    .iter()
                    .map(|(name, value)| match value {
                        Value::String(text) => Ok((name.clone(), vec![text.clone()])),
                        Value::Array(list) => list.iter().map(|v| strings_item(key, v)).collect::<Result<_, _>>().map(|l| (name.clone(), l)),
                        _ => Err(wrong()),
                    })
                    .collect()
            })
            .collect()
    }

    /// A list of strings as a set, empty when the key is absent.
    ///
    /// # Errors
    /// Fails when the value is not a list of strings.
    pub fn optional_strings(&self, key: &str) -> Result<BTreeSet<String>, BodyError> {
        match self.table.get(key) {
            None => Ok(BTreeSet::new()),
            Some(Value::Array(items)) => items.iter().map(|item| strings_item(key, item)).collect(),
            Some(_) => Err(BodyError::missing(format!(
                "'{key}' must be a list of strings"
            ))),
        }
    }
}

fn strings_item(key: &str, item: &Value) -> Result<String, BodyError> {
    match item {
        Value::String(text) => Ok(text.clone()),
        _ => Err(BodyError::missing(format!(
            "'{key}' must hold only strings"
        ))),
    }
}
