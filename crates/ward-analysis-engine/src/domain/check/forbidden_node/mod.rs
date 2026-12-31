//! `forbidden-node`: reports each node of the filter's kinds that meets a condition.
//!
//! - `mod.rs`: [`ForbiddenNodeCheck`], which selects the nodes and builds each match.
//! - `condition.rs`: [`Condition`], the conditions a node must meet, and the dispatch over them.
//! - `structure.rs`: the conditions on the node's shape, children, parent, ancestors and path.
//! - `text.rs`: the conditions on the text of the node, its parent, the file and an ancestor.
//! - `scope.rs`: the conditions on the nearest enclosing function, or the file.
//! - `position.rs`: [`Position`], the conditions on where a node stands among its siblings and ancestors.
//! - `test_nodes.rs`: the syntax nodes that the tests of the conditions build.
mod condition;
mod position;
mod scope;
mod structure;
#[cfg(test)]
mod test_nodes;
mod text;

pub use condition::{AncestorFilter, Condition, ScopeFilter};
pub use position::{Implicit, Position};
pub(super) use position::AncestorAnswers;

use super::node_filter::NodeFilter;
use super::rule_check::RuleCheck;
use super::walk::{Visit, text};
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};

/// Reports each node of the filter's kinds, limited by the [`Condition`] when it has any part.
#[derive(Debug, Clone)]
pub struct ForbiddenNodeCheck {
    filter: NodeFilter,
    condition: Condition,
    message: String,
    certainty: Certainty,
    contextual: Option<ContextMessage>,
}

/// A message for the nodes that have an ancestor of one of the kinds.
#[derive(Debug, Clone)]
pub struct ContextMessage {
    /// The ancestor kinds.
    pub kinds: BTreeSet<String>,
    /// The message in that context.
    pub message: String,
}

impl ForbiddenNodeCheck {
    /// A check over `filter`; `{value}` in `message` is the node's text.
    #[must_use]
    pub const fn new(filter: NodeFilter, condition: Condition, message: String) -> Self {
        Self {
            filter,
            condition,
            message,
            certainty: Certainty::High,
            contextual: None,
        }
    }

    /// The same check, giving `contextual` as the message where it applies.
    #[must_use]
    pub fn with_context_message(self, contextual: Option<ContextMessage>) -> Self {
        Self { contextual, ..self }
    }

    /// The same check, reporting each match with `certainty`.
    #[must_use]
    pub fn with_certainty(self, certainty: Certainty) -> Self {
        Self { certainty, ..self }
    }
}

impl ForbiddenNodeCheck {
    fn message_for(&self, visit: &Visit<'_>) -> &str {
        match &self.contextual {
            Some(context) if visit.ancestors.iter().any(|a| context.kinds.contains(a.kind.as_str())) => &context.message,
            _ => &self.message,
        }
    }

    fn certainty_of(&self, node: &SyntaxNode) -> Certainty {
        if self.condition.high_shapes.iter().any(|shape| shape.matches(node)) {
            Certainty::High
        } else {
            self.certainty
        }
    }
}

impl RuleCheck for ForbiddenNodeCheck {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.filter.plain_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let root_clear = self.condition.root_clear_for_file(root);
        let nodes = scope::ScopeNodes::default();
        let answers = AncestorAnswers::default();
        self.filter
            .select_where(root, unit.path(), &|visit| self.condition.holds(visit, root_clear, &nodes, &answers) && self.condition.source_ok(visit.node, unit.text()))
            .into_iter()
            .map(|visit| {
                RuleMatch::at(
                    self.condition.reported(&visit).span,
                    self.message_for(&visit)
                        .replace("{value}", &text(visit.node))
                        .replace("{max}", ""),
                )
                .with_certainty(self.certainty_of(visit.node))
            })
            .collect()
    }
}
