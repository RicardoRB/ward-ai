//! What the typed checks share: a check built around a finder that reads the type facts.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// Finds the places of one typed check in a tree.
pub type TypedFind = Box<dyn Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Span> + Send + Sync>;

/// A check that reports its message at each span its finder returns, given the type facts of the
/// unit; a fact the resolver could not answer is unknown and the finder reports nothing for it.
pub struct TypedCheck {
    message: String,
    need: FactNeed,
    find: TypedFind,
}

impl TypedCheck {
    /// A check with the message of the rule, what it reads and its finder.
    #[must_use]
    pub fn new(message: String, need: FactNeed, find: TypedFind) -> Self {
        Self {
            message,
            need,
            find,
        }
    }
}

impl RuleCheck for TypedCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        (self.find)(root, types)
            .into_iter()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// Finds the places, with their `{value}`, of one typed check in a tree.
pub type TypedHitFind = Box<dyn Fn(&SyntaxNode, &UnitTypeFacts) -> Vec<Hit> + Send + Sync>;

/// Like [`TypedCheck`], for a message that names a value per place.
pub struct TypedHitCheck {
    message: String,
    need: FactNeed,
    find: TypedHitFind,
}

impl TypedHitCheck {
    /// A check with the message of the rule, what it reads and its finder.
    #[must_use]
    pub fn new(message: String, need: FactNeed, find: TypedHitFind) -> Self {
        Self {
            message,
            need,
            find,
        }
    }
}

impl RuleCheck for TypedHitCheck {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        self.need.clone()
    }

    fn matches_typed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
    ) -> Vec<RuleMatch> {
        (self.find)(root, types)
            .into_iter()
            .map(|hit| {
                let found = RuleMatch::at(hit.span, self.message.replace("{value}", &hit.value));
                if hit.low { found.with_certainty(Certainty::Low) } else { found }
            })
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// The descendants of `node` of kind `kind`, in source order, `node` excluded.
#[must_use]
pub fn descendants<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == kind {
            found.push(child);
        }
        found.extend(descendants(child, kind));
    }
    found
}

/// Every descendant of `node`, in source order, `node` excluded.
#[must_use]
pub fn all_descendants(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        found.push(child);
        found.extend(all_descendants(child));
    }
    found
}

/// A place a check found; `{value}` in the rule message becomes `value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Where.
    pub span: Span,
    /// What `{value}` stands for, empty when the message has none.
    pub value: String,
    /// What `{max}` stands for when it differs per place; empty keeps the rule's own limit.
    pub limit: String,
    /// Whether this place alone is reported with low certainty.
    pub low: bool,
}

impl Hit {
    /// A place with nothing to say about it.
    #[must_use]
    pub const fn at(span: Span) -> Self {
        Self {
            span,
            value: String::new(),
            limit: String::new(),
            low: false,
        }
    }

    /// A place, with the text `{value}` stands for.
    #[must_use]
    pub fn with(span: Span, value: impl Into<String>) -> Self {
        Self {
            span,
            value: value.into(),
            limit: String::new(),
            low: false,
        }
    }

    /// A place, with the text `{value}` and the text `{max}` stand for.
    #[must_use]
    pub fn with_limit(span: Span, value: impl Into<String>, limit: impl Into<String>) -> Self {
        Self {
            span,
            value: value.into(),
            limit: limit.into(),
            low: false,
        }
    }

    /// The same place, reported with low certainty.
    #[must_use]
    pub const fn low(mut self) -> Self {
        self.low = true;
        self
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
        Self { message, find, certainty: Certainty::High }
    }

    /// The same check, reporting every finding with low certainty: it decides from a written
    /// name where it has no type fact to confirm it.
    #[must_use]
    pub fn low(mut self) -> Self {
        self.certainty = Certainty::Low;
        self
    }
}

impl FindCheck {
    fn fill(&self, hit: &Hit) -> String {
        let message = self.message.replace("{value}", &hit.value);
        if hit.limit.is_empty() {
            message
        } else {
            message.replace("{max}", &hit.limit)
        }
    }
}

impl RuleCheck for FindCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, unit)
            .into_iter()
            .map(|hit| {
                let certainty = if hit.low { Certainty::Low } else { self.certainty };
                RuleMatch::at(hit.span, self.fill(&hit)).with_certainty(certainty)
            })
            .collect()
    }
}
