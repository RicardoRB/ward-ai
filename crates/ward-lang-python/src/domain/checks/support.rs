//! What every Python check shares: a place found in a tree, and the check built around a finder.
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{FlowView, RuleCheck, ScopeView, UnitViews};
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
    certainty: Certainty,
}

impl FindCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub fn new(message: String, find: FindBoxed) -> Self {
        Self {
            message,
            find,
            certainty: Certainty::High,
        }
    }

    /// The same check, reporting each finding with `certainty`.
    #[must_use]
    pub fn with_certainty(self, certainty: Certainty) -> Self {
        Self { certainty, ..self }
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
                .with_certainty(self.certainty)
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

/// A boxed finder that reads the scopes of the unit.
pub type ScopedBoxed = Box<dyn Fn(&SyntaxNode, &ScopeView) -> Vec<Hit> + Send + Sync>;

/// A boxed finder that reads the scopes and the path of the unit.
pub type UnitScopedBoxed =
    Box<dyn Fn(&SyntaxNode, &SourceUnit, &ScopeView) -> Vec<Hit> + Send + Sync>;

/// A check that reads the scopes of a unit and reports its message at each place it finds.
pub struct ScopedCheck {
    message: String,
    find: UnitScopedBoxed,
    certainty: Certainty,
}

impl ScopedCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub fn new(message: String, find: UnitScopedBoxed) -> Self {
        Self { message, find, certainty: Certainty::High }
    }

    /// The same check, reporting each finding with `certainty`.
    #[must_use]
    pub fn with_certainty(self, certainty: Certainty) -> Self {
        Self { certainty, ..self }
    }

    /// A check whose finder does not need the unit.
    #[must_use]
    pub fn of_scopes(message: String, find: ScopedBoxed) -> Self {
        Self::new(message, Box::new(move |root, _unit, view| find(root, view)))
    }
}

impl RuleCheck for ScopedCheck {
    /// Finds nothing: without the scopes of the unit the check has nothing to read.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        (self.find)(root, unit, view)
            .into_iter()
            .map(|hit| {
                RuleMatch::at(hit.span, self.message.replace("{value}", &hit.value))
                    .with_certainty(self.certainty)
            })
            .collect()
    }
}

/// A finder that reads the control-flow graphs of the unit.
pub type FlowFind = fn(&SyntaxNode, &FlowView) -> Vec<Hit>;

/// A check that reads the control-flow graphs of a unit and reports its message at each place.
pub struct FlowCheck {
    message: String,
    find: FlowFind,
}

impl FlowCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String, find: FlowFind) -> Self {
        Self { message, find }
    }
}

impl RuleCheck for FlowCheck {
    /// Finds nothing: without the graphs of the unit the check has nothing to read.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(flow) = &views.flow else {
            return Vec::new();
        };
        (self.find)(root, flow)
            .into_iter()
            .map(|hit| RuleMatch::at(hit.span, self.message.replace("{value}", &hit.value)))
            .collect()
    }
}
