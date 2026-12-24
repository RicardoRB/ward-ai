//! The check of a loop condition that nothing in the loop changes.

use super::support::{ViewedCheck, covers, sort_by_start};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingKind, NameReference, ReferenceAccess, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::{ScopeView, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";
const SEQUENCE: &str = "expressionSequence";

/// The kinds that make an expression depend on more than the variables it names: a call, a member
/// access, a creation, a wait and every change.
const DYNAMIC: [&str; 14] = [
    "arguments",
    "'.'",
    "'?.'",
    "'['",
    "'new'",
    "'await'",
    "yieldStatement",
    "'='",
    "assignmentOperator",
    "'++'",
    "'--'",
    "'delete'",
    "anonymousFunction",
    "templateStringLiteral",
];

/// Reports each variable of a loop condition that neither the loop nor a function that
/// the variable is shared with changes, so the condition keeps its first value. Reads of members,
/// calls, awaits and changes inside the condition make a group of it dynamic, and it is left alone.
#[derive(Debug, Clone)]
pub struct UnmodifiedLoopConditionCheck {
    message: String,
}

impl UnmodifiedLoopConditionCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn is_dynamic(node: &SyntaxNode) -> bool {
    DYNAMIC.contains(&node.kind.as_str()) || node.children.iter().any(is_dynamic)
}

/// The condition of a `while`, `do` or classic `for` loop.
fn condition(loop_node: &SyntaxNode) -> Option<&SyntaxNode> {
    let kinds: Vec<&str> = loop_node.children.iter().map(|part| part.kind.as_str()).collect();
    if kinds.first() == Some(&"'while'") || kinds.first() == Some(&"'do'") {
        return loop_node.children.iter().rfind(|part| part.kind == SEQUENCE);
    }
    if kinds.first() != Some(&"'for'") || !kinds.contains(&"';'") {
        return None;
    }
    let mut seen = 0;
    for part in &loop_node.children {
        match part.kind.as_str() {
            "';'" => seen += 1,
            "')'" => break,
            SEQUENCE if seen == 1 => return Some(part),
            _ => {}
        }
    }
    None
}

/// The operands of `&&` and `||` below the node, each one a group of the condition.
fn groups<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let parts: Vec<&SyntaxNode> = node.children.iter().filter(|part| part.kind != "comment").collect();
    match parts.as_slice() {
        [only] if node.kind == SEQUENCE || node.kind == SINGLE => groups(only, found),
        [left, op, right] if matches!(op.kind.as_str(), "'&&'" | "'||'") => {
            groups(left, found);
            groups(right, found);
        }
        [open, inner, close] if open.kind == "'('" && close.kind == "')'" => groups(inner, found),
        _ => found.push(node),
    }
}

/// The operands of the `&&` chain at the top of the condition.
fn conjuncts<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let parts: Vec<&SyntaxNode> = node.children.iter().filter(|part| part.kind != "comment").collect();
    match parts.as_slice() {
        [only] if node.kind == SEQUENCE || node.kind == SINGLE => conjuncts(only, found),
        [left, op, right] if op.kind == "'&&'" => {
            conjuncts(left, found);
            conjuncts(right, found);
        }
        [open, inner, close] if open.kind == "'('" && close.kind == "')'" => conjuncts(inner, found),
        _ => found.push(node),
    }
}

/// Whether the part of the condition can take another value while the loop runs.
fn changes(scopes: &UnitScopes, part: &SyntaxNode, loop_node: &SyntaxNode) -> bool {
    is_dynamic(part)
        || checked_reads(scopes, part)
            .iter()
            .filter_map(|reference| reference.resolved.as_ref())
            .any(|binding| is_modified(scopes, binding, &loop_node.span))
}

/// Whether an operand of the top `&&` chain can change: an operand that stays the same can then
/// only stop the loop, never keep it running, so the loop still ends.
fn ends_through_another_operand(scopes: &UnitScopes, test: &SyntaxNode, loop_node: &SyntaxNode) -> bool {
    let mut operands = Vec::new();
    conjuncts(test, &mut operands);
    operands.len() > 1 && operands.iter().any(|operand| changes(scopes, operand, loop_node))
}

/// The function or file scope that holds the scope.
fn function_of(scopes: &UnitScopes, scope: usize) -> usize {
    let mut current = scopes.scopes().get(scope);
    while let Some(found) = current {
        if matches!(found.kind, ScopeKind::Function | ScopeKind::Lambda | ScopeKind::Module) {
            return found.id;
        }
        current = scopes.parent(found);
    }
    scope
}

/// Whether the variable is written in the loop, or from a function other than the one that holds it.
fn is_modified(scopes: &UnitScopes, binding: &Binding, loop_span: &Span) -> bool {
    let owner = function_of(scopes, binding.scope);
    scopes.uses_of(binding).iter().any(|used| {
        used.access != ReferenceAccess::Read
            && (covers(loop_span, &used.span) || function_of(scopes, used.scope) != owner)
    })
}

fn is_variable(binding: &Binding) -> bool {
    matches!(binding.kind, BindingKind::Variable | BindingKind::Parameter | BindingKind::Constant)
}

/// The reads in the group, when all that they name is local to the function of the loop.
fn checked_reads<'s>(scopes: &'s UnitScopes, group: &SyntaxNode) -> Vec<&'s NameReference> {
    scopes
        .references()
        .iter()
        .filter(|reference| covers(&group.span, &reference.span))
        .collect()
}

fn report_group(scopes: &UnitScopes, group: &SyntaxNode, loop_node: &SyntaxNode) -> Vec<Span> {
    if is_dynamic(group) {
        return Vec::new();
    }
    let reads = checked_reads(scopes, group);
    let owner = reads.first().map(|reference| function_of(scopes, reference.scope));
    let bindings: Vec<(&NameReference, &Binding)> = reads
        .iter()
        .filter_map(|reference| reference.resolved.as_ref().map(|binding| (*reference, binding)))
        .collect();
    let local = bindings
        .iter()
        .all(|(_, binding)| is_variable(binding) && Some(function_of(scopes, binding.scope)) == owner);
    let unmodified = bindings.iter().all(|(_, binding)| !is_modified(scopes, binding, &loop_node.span));
    if bindings.is_empty() || !local || !unmodified {
        return Vec::new();
    }
    bindings.iter().map(|(reference, _)| reference.span).collect()
}

impl ViewedCheck for UnmodifiedLoopConditionCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = visits(root, &|kind| kind == "iterationStatement")
            .into_iter()
            .filter_map(|visit| condition(visit.node).map(|test| (visit.node, test)))
            .filter(|(loop_node, test)| !ends_through_another_operand(scopes, test, loop_node))
            .flat_map(|(loop_node, test)| {
                let mut parts = Vec::new();
                groups(test, &mut parts);
                parts
                    .into_iter()
                    .flat_map(|group| report_group(scopes, group, loop_node))
                    .collect::<Vec<_>>()
            })
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect();
        sort_by_start(&mut found);
        found
    }
}
