//! The conditions of the implicit-role rows of `aria-implicit-roles.tsv`, and the facts of an
//! element they read.
use super::table::TableError;
use std::collections::{BTreeMap, BTreeSet};

/// The facts of an element an implicit-role condition reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ElementFacts {
    /// The names of the attributes present.
    pub present: BTreeSet<String>,
    /// The static value of each attribute that has one.
    pub literals: BTreeMap<String, String>,
}

impl ElementFacts {
    fn has(&self, name: &str) -> bool {
        self.present.contains(name)
    }

    fn literal(&self, name: &str) -> Option<&str> {
        self.literals.get(name).map(String::as_str)
    }
}

/// A condition of an implicit-role row, written as in `aria-implicit-roles.tsv`: `-`, `has:A`,
/// `eq:A=V`, `eqany:A=V1|V2`, `has-any:A|B`, `alt-blank`, `alt-nonblank`, `select-single`, joined
/// by `+` when several must hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Always,
    Has(String),
    HasAny(Vec<String>),
    Equals(String, String),
    EqualsAny(String, Vec<String>),
    AltBlank,
    AltNonBlank,
    SelectSingle,
}

impl Condition {
    /// Reads a condition from its written form.
    ///
    /// # Errors
    /// Fails on a part this table format does not know.
    pub fn parse(text: &str) -> Result<Self, TableError> {
        let parts = text
            .split('+')
            .filter(|part| !part.is_empty())
            .map(Part::parse)
            .collect::<Result<_, _>>()?;
        Ok(Self { parts })
    }

    /// Whether every part holds for the element.
    #[must_use]
    pub fn holds(&self, facts: &ElementFacts) -> bool {
        self.parts.iter().all(|part| part.holds(facts))
    }
}

impl Part {
    fn parse(part: &str) -> Result<Self, TableError> {
        if let Some(rest) = part.strip_prefix("has-any:") {
            return Ok(Self::HasAny(alternatives(rest)));
        }
        if let Some(rest) = part.strip_prefix("has:") {
            return Ok(Self::Has(rest.to_owned()));
        }
        if let Some(rest) = part.strip_prefix("eqany:") {
            let (name, values) = pair(rest)?;
            return Ok(Self::EqualsAny(name, alternatives(&values)));
        }
        if let Some(rest) = part.strip_prefix("eq:") {
            let (name, value) = pair(rest)?;
            return Ok(Self::Equals(name, value));
        }
        Self::keyword(part)
    }

    fn keyword(part: &str) -> Result<Self, TableError> {
        match part {
            "-" => Ok(Self::Always),
            "alt-blank" => Ok(Self::AltBlank),
            "alt-nonblank" => Ok(Self::AltNonBlank),
            "select-single" => Ok(Self::SelectSingle),
            _ => Err(TableError::new(format!(
                "unknown implicit-role condition: {part}"
            ))),
        }
    }

    fn holds(&self, facts: &ElementFacts) -> bool {
        match self {
            Self::Always => true,
            Self::Has(name) => facts.has(name),
            Self::HasAny(names) => names.iter().any(|name| facts.has(name)),
            Self::Equals(name, value) => facts.literal(name) == Some(value.as_str()),
            Self::EqualsAny(name, values) => facts
                .literal(name)
                .is_some_and(|found| values.iter().any(|value| value == found)),
            Self::AltBlank => facts.literal("alt").is_some_and(is_blank),
            Self::AltNonBlank => facts.literal("alt").is_some_and(|alt| !is_blank(alt)),
            Self::SelectSingle => select_single(facts),
        }
    }
}

fn select_single(facts: &ElementFacts) -> bool {
    if facts.has("multiple") {
        return false;
    }
    facts
        .literal("size")
        .is_none_or(|size| size.parse::<i32>().is_ok_and(|count| count <= 1))
}

fn is_blank(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}

fn alternatives(text: &str) -> Vec<String> {
    text.split('|').map(str::to_owned).collect()
}

pub(super) fn pair(text: &str) -> Result<(String, String), TableError> {
    text.split_once('=')
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .ok_or_else(|| TableError::new(format!("name=value expected: {text}")))
}
