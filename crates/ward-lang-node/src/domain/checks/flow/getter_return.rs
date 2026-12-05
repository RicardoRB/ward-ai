//! Reports getters that can finish without returning a value, like ESLint `getter-return`.

use super::support::{falls_off_end, graph_of, graphs_of, returns_in};
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a getter whose body end is reachable at its head, and, unless `allowImplicit` is set,
/// each bare `return;`. A getter is a node with a direct `getter` child and a body. Without a
/// graph (a body that could not be lowered), a getter with no return at all is reported.
pub struct GetterReturnCheck {
    allow_implicit: bool,
    message: String,
}

impl GetterReturnCheck {
    /// The check with the ESLint option and the message of each finding.
    #[must_use]
    pub const fn new(allow_implicit: bool, message: String) -> Self {
        Self {
            allow_implicit,
            message,
        }
    }

    fn found(&self, root: &SyntaxNode, graphs: &[ControlFlowGraph]) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.collect(root, graphs, &mut found);
        found
    }

    fn collect(&self, node: &SyntaxNode, graphs: &[ControlFlowGraph], found: &mut Vec<RuleMatch>) {
        if is_getter(node) {
            self.check_getter(node, graphs, found);
        }
        for child in &node.children {
            self.collect(child, graphs, found);
        }
    }

    fn check_getter(
        &self,
        getter: &SyntaxNode,
        graphs: &[ControlFlowGraph],
        found: &mut Vec<RuleMatch>,
    ) {
        let mut returns = Vec::new();
        returns_in(&getter.children, &mut returns);
        let end_reachable = graph_of(graphs, getter).map_or(returns.is_empty(), falls_off_end);
        if end_reachable {
            found.push(RuleMatch::at(getter.span, self.message.clone()));
        }
        if !self.allow_implicit {
            for statement in returns {
                if !statement
                    .children
                    .iter()
                    .any(|child| child.kind == "expressionSequence")
                {
                    found.push(RuleMatch::at(statement.span, self.message.clone()));
                }
            }
        }
    }
}

/// A getter signature of a type or an ambient class has no body, so it returns nothing.
fn is_getter(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| child.kind == "getter")
        && node
            .children
            .iter()
            .any(|child| matches!(child.kind.as_str(), "functionBody" | "'{'"))
}

impl RuleCheck for GetterReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        self.found(root, &[])
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.found(root, graphs_of(views))
    }
}
