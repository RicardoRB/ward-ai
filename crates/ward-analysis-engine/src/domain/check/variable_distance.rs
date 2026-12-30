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
    group_uses: bool,
    fixed: fn(&SyntaxNode, &Span) -> bool,
}

impl VariableDistanceCheck {
    /// A check with the limit and message of the rule.
    #[must_use]
    pub fn new(max: usize, message: String) -> Self {
        Self { max, message, group_uses: false, fixed: |_, _| false }
    }

    /// The same check with the rules of a language: a statement that declares a variable first
    /// used by the same statement as the checked one is not counted, as no order puts both next
    /// to their use, and a variable whose declaration `fixed` accepts, given the tree and the
    /// name's place, has to stay where it is.
    #[must_use]
    pub const fn with_rules(mut self, fixed: fn(&SyntaxNode, &Span) -> bool) -> Self {
        self.group_uses = true;
        self.fixed = fixed;
        self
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
            .flat_map(|scope| scope.bindings.iter().map(move |binding| (scope, binding)))
            .filter(|(_, binding)| binding.kind == BindingKind::Variable)
            .filter(|(scope, binding)| self.is_far(root, scopes, &scope.bindings, binding))
            .map(|(_, binding)| binding)
            .filter(|binding| !(self.fixed)(root, &binding.declaration))
            .map(|binding| RuleMatch::at(binding.declaration, message.replace("{value}", &binding.name)))
            .collect();
        found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        found
    }
}

impl VariableDistanceCheck {
    /// Whether more than `max` statements stand between the variable and its first use; `others`
    /// are the bindings of its scope.
    fn is_far(&self, root: &SyntaxNode, scopes: &UnitScopes, others: &[Binding], binding: &Binding) -> bool {
        let Some(read) = first_use(binding, scopes) else {
            return false;
        };
        let Some((between, target)) = between(root, &binding.declaration, &read) else {
            return false;
        };
        if between.len() <= self.max || !self.group_uses {
            return between.len() > self.max;
        }
        let grouped: Vec<usize> = others
            .iter()
            .filter(|other| other.kind == BindingKind::Variable)
            .filter(|other| first_use(other, scopes).is_some_and(|read| covers(target, &read)))
            .map(|other| other.declaration.start_offset())
            .collect();
        let counted = between
            .iter()
            .filter(|item| !grouped.iter().any(|at| item.span.start_offset() <= *at && *at < item.span.end_offset()))
            .count();
        counted > self.max
    }
}

/// The first place the variable is used, a write included: an assignment is its first use.
fn first_use(binding: &Binding, scopes: &UnitScopes) -> Option<Span> {
    let declared = binding.declaration.start_offset();
    scopes.uses_of(binding).iter().map(|usage| usage.span).filter(|span| span.start_offset() != declared).min_by_key(Span::start_offset)
}

/// The statements between the one that declares and the one that reads, and that one, in the
/// innermost list that holds both apart.
fn between<'a>(root: &'a SyntaxNode, declaration: &Span, read: &Span) -> Option<(Vec<&'a SyntaxNode>, &'a SyntaxNode)> {
    let mut node = root;
    loop {
        let siblings = items(node);
        let from = holding(&siblings, declaration)?;
        let to = holding(&siblings, read)?;
        if from != to {
            return (to > from).then(|| (siblings[from + 1..to].to_vec(), siblings[to]));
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
    items.iter().position(|item| covers(item, span))
}

fn covers(item: &SyntaxNode, span: &Span) -> bool {
    item.span.start_offset() <= span.start_offset() && span.start_offset() < item.span.end_offset()
}
