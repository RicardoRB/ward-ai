//! A check built around a finder: it reports the rule's message at each span the finder returns.
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Finds the places of one check in a tree.
pub type Find = fn(&SyntaxNode) -> Vec<Span>;

/// A check that reports its message at each span its finder returns.
pub struct FindCheck {
    message: String,
    find: Find,
}

impl FindCheck {
    /// A check with the message of the rule and its finder.
    #[must_use]
    pub const fn new(message: String, find: Find) -> Self {
        Self { message, find }
    }
}

impl RuleCheck for FindCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root)
            .into_iter()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

/// Finds the places of one check in a tree, each with the text that stands for its placeholder.
pub type ValueFind = fn(&SyntaxNode) -> Vec<(Span, String)>;

/// A check that reports its message, `mark` replaced by the value, at each place its finder
/// returns.
pub struct ValueCheck {
    message: String,
    mark: &'static str,
    find: ValueFind,
}

impl ValueCheck {
    /// A check with the message of the rule, the placeholder it uses and its finder.
    #[must_use]
    pub const fn new(message: String, mark: &'static str, find: ValueFind) -> Self {
        Self { message, mark, find }
    }
}

impl RuleCheck for ValueCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root)
            .into_iter()
            .map(|(span, value)| RuleMatch::at(span, self.message.replace(self.mark, &value)))
            .collect()
    }
}

/// Finds the places of one check in a tree and the file it belongs to.
pub type UnitFind = fn(&SyntaxNode, &SourceUnit) -> Vec<Span>;

/// A check that reports its message at each span its finder returns, with the file in hand.
pub struct UnitFindCheck {
    message: String,
    find: UnitFind,
}

impl UnitFindCheck {
    /// A check with the message of the rule and its finder.
    #[must_use]
    pub const fn new(message: String, find: UnitFind) -> Self {
        Self { message, find }
    }
}

impl RuleCheck for UnitFindCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, unit)
            .into_iter()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

/// Finds the places of one check in a tree and its file, each with the text that stands for the
/// message's placeholder.
pub type UnitValueFind = fn(&SyntaxNode, &SourceUnit) -> Vec<(Span, String)>;

/// A check that reports its message, `mark` replaced by the value, at each place its finder
/// returns, with the file in hand.
pub struct UnitValueCheck {
    message: String,
    mark: &'static str,
    find: UnitValueFind,
}

impl UnitValueCheck {
    /// A check with the message of the rule, the placeholder it uses and its finder.
    #[must_use]
    pub const fn new(message: String, mark: &'static str, find: UnitValueFind) -> Self {
        Self { message, mark, find }
    }
}

impl RuleCheck for UnitValueCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, unit)
            .into_iter()
            .map(|(span, value)| RuleMatch::at(span, self.message.replace(self.mark, &value)))
            .collect()
    }
}
