//! The check of variables declared far from their first use, a read or an assignment, as in
//! Checkstyle: a variable that the next statement assigns is used there.

use super::support::{ViewedCheck, fill, holds_offset, sort_by_start};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

const WRAPPERS: [&str; 4] = ["statements", "statements_impl", "stmt", "statementList"];

/// The children of a node, with the statement-list wrappers replaced by the statements they hold;
/// a comment is not a statement.
fn items(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == "comment" {
            continue;
        }
        if WRAPPERS.contains(&child.kind.as_str()) {
            found.extend(items(child));
        } else {
            found.push(child);
        }
    }
    found
}

fn index_holding(items: &[&SyntaxNode], span: &Span) -> Option<usize> {
    items
        .iter()
        .position(|item| holds_offset(&item.span, span.start_offset()))
}

/// The number of statements strictly between the declaration and the use, counted among the
/// items of the lowest node that holds both; none when the use does not follow the declaration.
fn distance(root: &SyntaxNode, declaration: &Span, usage: &Span) -> Option<usize> {
    let mut node = root;
    loop {
        let siblings = items(node);
        let from = index_holding(&siblings, declaration)?;
        let to = index_holding(&siblings, usage)?;
        if from != to {
            // The parts of a loop are one statement: a header declaration is used by its own loop.
            return (to > from && node.kind != "iterationStatement").then(|| to - from - 1);
        }
        node = siblings[from];
    }
}

fn first_use(binding: &Binding, scopes: &UnitScopes) -> Option<Span> {
    scopes
        .uses_of(binding)
        .iter()
        .map(|usage| usage.span)
        .filter(|usage| usage.start_offset() != binding.declaration.start_offset())
        .min_by_key(Span::start_offset)
}

/// Reports a variable first used more than `max` statements after the one that declares it;
/// `{value}` in the message is the name and `{max}` the limit.
#[derive(Debug, Clone)]
pub struct VariableDistanceCheck {
    max: usize,
    message: String,
}

impl VariableDistanceCheck {
    /// The check.
    #[must_use]
    pub const fn new(max: usize, message: String) -> Self {
        Self { max, message }
    }

    fn too_far(&self, root: &SyntaxNode, binding: &Binding, scopes: &UnitScopes) -> bool {
        first_use(binding, scopes)
            .and_then(|usage| distance(root, &binding.declaration, &usage))
            .is_some_and(|far| far > self.max)
    }
}

impl ViewedCheck for VariableDistanceCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let max = self.max.to_string();
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| matches!(scope.kind, ScopeKind::Function | ScopeKind::Block))
            .flat_map(|scope| &scope.bindings)
            .filter(|binding| binding.kind == BindingKind::Variable)
            .filter(|binding| self.too_far(root, binding, scopes))
            .map(|binding| {
                let message = fill(&self.message, &binding.name).replace("{max}", &max);
                RuleMatch::at(binding.declaration, message)
            })
            .collect();
        sort_by_start(&mut found);
        found
    }
}
