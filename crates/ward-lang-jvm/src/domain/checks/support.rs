//! What the typed checks share: a check built around a finder that reads the type facts.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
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
