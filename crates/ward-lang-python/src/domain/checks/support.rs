//! What every Python check shares: a place found in a tree, and the check built around a finder.
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A place a check found; `{value}` in the rule message becomes `value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Where.
    pub span: Span,
    /// What `{value}` stands for, empty when the message has none.
    pub value: String,
}

impl Hit {
    /// A place with nothing to say about it.
    #[must_use]
    pub const fn at(span: Span) -> Self {
        Self {
            span,
            value: String::new(),
        }
    }

    /// A place, with the text `{value}` stands for.
    #[must_use]
    pub fn with(span: Span, value: impl Into<String>) -> Self {
        Self {
            span,
            value: value.into(),
        }
    }
}

/// Finds the places of one check in a tree.
pub type Find = fn(&SyntaxNode, &SourceUnit) -> Vec<Hit>;

/// A boxed finder that captured the parameters of a rule body.
pub type FindBoxed = Box<dyn Fn(&SyntaxNode, &SourceUnit) -> Vec<Hit> + Send + Sync>;

/// A check that reports its message at each place its finder returns.
pub struct FindCheck {
    message: String,
    find: FindBoxed,
}

impl FindCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub fn new(message: String, find: FindBoxed) -> Self {
        Self { message, find }
    }
}

impl RuleCheck for FindCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, unit)
            .into_iter()
            .map(|hit| {
                RuleMatch::at(
                    hit.span,
                    self.message
                        .replace("{value}", &hit.value)
                        .replace("{method}", &hit.value),
                )
            })
            .collect()
    }
}

/// A pattern written for `java.util.regex`, compiled once.
///
/// # Panics
/// Panics when the pattern is invalid, which is a mistake in the source, not in a rule.
#[must_use]
pub fn java_pattern(pattern: &str) -> JavaRegex {
    JavaRegex::new(pattern).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// A lazily compiled built-in pattern.
pub type Pattern = LazyLock<JavaRegex>;
