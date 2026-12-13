//! The shared check of a local variable first used far from its declaration, as
//! `VariableDistanceCheck` measures it.
use super::{RuleCheck, UnitViews};
use crate::domain::rule::RuleMatch;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, ScopeKind, UnitScopes};

const WRAPPERS: [&str; 4] = ["statements", "statements_impl", "stmt", "statementList"];

/// Reports a function or block variable first used more than `max` statements after the
/// statement that declares it; `{value}` is its name and `{max}` the limit.
pub struct VariableDistanceCheck {
    max: usize,
    message: String,
}

impl VariableDistanceCheck {
    /// A check with the limit and message of the rule.
    #[must_use]
    pub fn new(max: usize, message: String) -> Self {
        Self { max, message }
    }
}

impl RuleCheck for VariableDistanceCheck {
    /// Finds nothing: the check reads the scopes.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = &views.scopes else {
            return Vec::new();
        };
        let scopes = view.scopes();
        let message = self.message.replace("{max}", &self.max.to_string());
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Block))
            .flat_map(|scope| scope.bindings.iter())
            .filter(|binding| binding.kind == BindingKind::Variable)
            .filter(|binding| first_use(binding, scopes).and_then(|read| distance(root, &binding.declaration, &read)).is_some_and(|far| far > self.max))
            .map(|binding| RuleMatch::at(binding.declaration, message.replace("{value}", &binding.name)))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

/// The first place the variable is used, a write included: an assignment is its first use.
fn first_use(binding: &Binding, scopes: &UnitScopes) -> Option<Span> {
    let declared = binding.declaration.start_offset();
    scopes.uses_of(binding).iter().map(|usage| usage.span).filter(|span| span.start_offset() != declared).min_by_key(Span::start_offset)
}

fn distance(root: &SyntaxNode, declaration: &Span, read: &Span) -> Option<usize> {
    let mut node = root;
    loop {
        let siblings = items(node);
        let from = holding(&siblings, declaration)?;
        let to = holding(&siblings, read)?;
        if from != to {
            return (to > from).then(|| to - from - 1);
        }
        node = siblings[from];
    }
}

fn items(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if WRAPPERS.contains(&child.kind.as_str()) {
            found.extend(items(child));
        } else if !child.kind.contains("comment") {
            found.push(child);
        }
    }
    found
}

fn holding(items: &[&SyntaxNode], span: &Span) -> Option<usize> {
    items.iter().position(|item| item.span.start_offset() <= span.start_offset() && span.start_offset() < item.span.end_offset())
}
