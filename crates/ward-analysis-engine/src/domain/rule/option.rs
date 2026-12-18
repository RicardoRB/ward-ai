//! The options a rule row declares and the values `ward-rules.toml` sets for them.
use crate::domain::regex::JavaRegex;
use std::fmt;
use ward_analysis_api::domain::error::InvalidArgument;

/// The value types of an option, as the `type` key of its declaration writes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleOptionType {
    /// A whole number, bounded by `min` and `max`.
    Integer,
    /// A number, whole or fractional, at least `min`.
    Number,
    /// `true` or `false`.
    Boolean,
    /// Any text.
    String,
    /// Text that is a valid regular expression.
    Regex,
    /// A list of texts.
    StringList,
    /// One of the texts in `values`.
    Enum,
    /// A list of tables whose values are texts or lists of texts.
    TableList,
}

impl RuleOptionType {
    const ALL: [Self; 8] = [
        Self::Integer,
        Self::Number,
        Self::Boolean,
        Self::String,
        Self::Regex,
        Self::StringList,
        Self::Enum,
        Self::TableList,
    ];

    /// The type written as `key`, such as `string-list`.
    #[must_use]
    pub fn by_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// The name used in rule rows.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Integer => "integer",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::String => "string",
            Self::Regex => "regex",
            Self::StringList => "string-list",
            Self::Enum => "enum",
            Self::TableList => "table-list",
        }
    }
}

/// A value read from TOML.
#[derive(Debug, Clone, PartialEq)]
pub enum OptionValue {
    /// A whole number.
    Integer(i64),
    /// A fractional number.
    Float(f64),
    /// `true` or `false`.
    Boolean(bool),
    /// Text.
    Text(String),
    /// A list.
    List(Vec<OptionValue>),
    /// A table, its keys in file order.
    Table(Vec<(String, OptionValue)>),
}

impl fmt::Display for OptionValue {
    /// The text `String.valueOf` gives in Java: a string without quotes, a list as `[a, b]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::Float(value) => write!(f, "{value:?}"),
            Self::Boolean(value) => write!(f, "{value}"),
            Self::Text(value) => f.write_str(value),
            Self::List(values) => {
                let items: Vec<String> = values.iter().map(ToString::to_string).collect();
                write!(f, "[{}]", items.join(", "))
            }
            Self::Table(entries) => {
                let items: Vec<String> = entries.iter().map(|(key, value)| format!("{key} = {value}")).collect();
                write!(f, "{{ {} }}", items.join(", "))
            }
        }
    }
}

/// One configurable option of a rule, declared on its row next to the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleOption {
    name: String,
    kind: RuleOptionType,
    parameter: String,
    min: i64,
    max: i64,
    values: Vec<String>,
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl RuleOption {
    /// An option without bounds or values whose parameter has the name of the option.
    #[must_use]
    pub fn new(name: &str, kind: RuleOptionType) -> Self {
        Self::bounded(name, kind, i64::MIN, i64::MAX)
    }

    /// An integer option that is at least `min`.
    #[must_use]
    pub fn integer(name: &str, min: i64) -> Self {
        Self::bounded(name, RuleOptionType::Integer, min, i64::MAX)
    }

    fn bounded(name: &str, kind: RuleOptionType, min: i64, max: i64) -> Self {
        Self {
            name: name.to_owned(),
            kind,
            parameter: name.to_owned(),
            min,
            max,
            values: Vec::new(),
        }
    }

    /// An option as a rule row declares it; an empty `parameter` means the name.
    ///
    /// # Errors
    /// Fails when the name is not lower case with `-`, the range is empty, or an enum has no
    /// values.
    pub fn declared(
        name: &str,
        kind: RuleOptionType,
        parameter: Option<&str>,
        range: (i64, i64),
        values: Vec<String>,
    ) -> Result<Self, InvalidArgument> {
        if !valid_name(name) {
            return Err(InvalidArgument::new(format!(
                "option name must be lower case with '-', found: {name}"
            )));
        }
        if range.0 > range.1 {
            return Err(InvalidArgument::new(format!(
                "option '{name}' has min greater than max"
            )));
        }
        if kind == RuleOptionType::Enum && values.is_empty() {
            return Err(InvalidArgument::new(format!(
                "enum option '{name}' needs values"
            )));
        }
        let parameter = parameter.filter(|p| !p.trim().is_empty()).unwrap_or(name);
        Ok(Self {
            name: name.to_owned(),
            kind,
            parameter: parameter.to_owned(),
            min: range.0,
            max: range.1,
            values,
        })
    }

    /// The option name, as `ward-rules.toml` writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The value type.
    #[must_use]
    pub const fn kind(&self) -> RuleOptionType {
        self.kind
    }

    /// The body key the option overrides.
    #[must_use]
    pub fn parameter(&self) -> &str {
        &self.parameter
    }

    /// The lowest allowed value, or `i64::MIN` when there is no bound.
    #[must_use]
    pub const fn min(&self) -> i64 {
        self.min
    }

    /// The highest allowed value, or `i64::MAX` when there is no bound.
    #[must_use]
    pub const fn max(&self) -> i64 {
        self.max
    }

    /// The allowed texts of an enum option.
    #[must_use]
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Why `value` is not allowed, or `None` when it is.
    #[must_use]
    pub fn problem(&self, value: &OptionValue) -> Option<String> {
        match self.kind {
            RuleOptionType::Integer => self.integer_problem(value),
            RuleOptionType::Number => self.number_problem(value),
            RuleOptionType::Regex => regex_problem(value),
            RuleOptionType::StringList => list_problem(value),
            RuleOptionType::Enum => self.enum_problem(value),
            RuleOptionType::TableList => table_list_problem(value),
            RuleOptionType::Boolean => simple_problem(value, true),
            RuleOptionType::String => simple_problem(value, false),
        }
    }

    fn integer_problem(&self, value: &OptionValue) -> Option<String> {
        let fits = matches!(value, OptionValue::Integer(n) if *n >= self.min && *n <= self.max);
        (!fits).then(|| wrong(&format!("an integer{}", self.range()), value))
    }

    fn number_problem(&self, value: &OptionValue) -> Option<String> {
        let number = match value {
            OptionValue::Integer(n) => Some(*n as f64),
            OptionValue::Float(n) => Some(*n),
            _ => None,
        };
        let fits = number.is_some_and(|n| n >= self.min as f64 && n <= self.max as f64);
        (!fits).then(|| wrong(&format!("a number{}", self.range()), value))
    }

    fn range(&self) -> String {
        match (self.min != i64::MIN, self.max != i64::MAX) {
            (true, true) => format!(" between {} and {}", self.min, self.max),
            (true, false) => format!(" >= {}", self.min),
            (false, true) => format!(" <= {}", self.max),
            (false, false) => String::new(),
        }
    }

    fn enum_problem(&self, value: &OptionValue) -> Option<String> {
        match value {
            OptionValue::Text(text) if self.values.contains(text) => None,
            _ => Some(wrong(
                &format!("one of [{}]", self.values.join(", ")),
                value,
            )),
        }
    }
}

fn simple_problem(value: &OptionValue, boolean: bool) -> Option<String> {
    let fits = if boolean {
        matches!(value, OptionValue::Boolean(_))
    } else {
        matches!(value, OptionValue::Text(_))
    };
    (!fits).then(|| wrong(if boolean { "true or false" } else { "a string" }, value))
}

fn regex_problem(value: &OptionValue) -> Option<String> {
    let OptionValue::Text(text) = value else {
        return Some(wrong("a regular expression string", value));
    };
    JavaRegex::new(text)
        .err()
        .map(|error| format!("expected a valid regular expression: {}", error.reason()))
}

fn list_problem(value: &OptionValue) -> Option<String> {
    let fits = matches!(value, OptionValue::List(items)
        if items.iter().all(|item| matches!(item, OptionValue::Text(_))));
    (!fits).then(|| wrong("a list of strings", value))
}

fn table_list_problem(value: &OptionValue) -> Option<String> {
    let text_or_texts = |item: &OptionValue| match item {
        OptionValue::Text(_) => true,
        OptionValue::List(items) => items.iter().all(|item| matches!(item, OptionValue::Text(_))),
        _ => false,
    };
    let fits = matches!(value, OptionValue::List(items)
        if items.iter().all(|item| matches!(item, OptionValue::Table(entries)
            if entries.iter().all(|(_, entry)| text_or_texts(entry)))));
    (!fits).then(|| wrong("a list of tables of strings or lists of strings", value))
}

fn wrong(expected: &str, value: &OptionValue) -> String {
    let got = match value {
        OptionValue::Text(text) => format!("\"{text}\""),
        other => other.to_string(),
    };
    format!("expected {expected}, got {got}")
}
