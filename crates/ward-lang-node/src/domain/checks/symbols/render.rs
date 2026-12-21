//! Checks of React state: a setter called while the component renders, and state that is mutated and
//! then handed to its own setter.
//!
//! A setter call is in the render path when no function sits between it and the component, so a call
//! in an effect, a handler or a callback is not reported. A call in an `if` whose condition reads
//! the value the setter sets is not reported either: that is how a component adjusts its state to a
//! changed prop while it renders. The setter must belong to a `useState` or `useReducer` of the same
//! component. The state mutation check follows a state value, a name that resolves to the first
//! binding of a `useState`, within one function.

use super::react::{argument_expressions, body_roots, call_parts, components, functions, member_of, walk_shallow};
use super::stability::{StatePair, react_imports, state_pairs};
use super::tree::dotted_name;
use crate::domain::checks::scoped::support::{ViewedCheck, covers, fill, sort_by_start};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::NameReference;
use ward_analysis_engine::domain::check::{ScopeView, first_leaf, leaves, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const MUTATORS: [&str; 9] = ["push", "pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"];
const SAME_REFERENCE: [&str; 4] = ["sort", "reverse", "fill", "copyWithin"];

type References<'a> = BTreeMap<usize, &'a NameReference>;

fn references<'a>(view: &'a ScopeView) -> References<'a> {
    view.scopes().references().iter().map(|reference| (reference.span.start_offset(), reference)).collect()
}

/// The declaration offset of the binding a name written at the start of `node` resolves to.
fn binding_of(node: &SyntaxNode, references: &References<'_>) -> Option<usize> {
    let leaf = first_leaf(node)?;
    references.get(&leaf.span.start_offset())?.resolved.as_ref().map(|binding| binding.declaration.start_offset())
}

/// Reports a setter of the state of a component called in its render path. The message carries
/// `{value}`, the name of the setter.
#[derive(Debug, Clone)]
pub struct SetStateInRenderCheck(pub String);

impl ViewedCheck for SetStateInRenderCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let imports = react_imports(root);
        let pairs = state_pairs(root, &imports);
        if pairs.is_empty() {
            return Vec::new();
        }
        let references = references(view);
        let mut found = Vec::new();
        for component in components(root, &imports) {
            walk_shallow(&body_roots(component), &mut |node, above| {
                let Some((callee, _)) = call_parts(node) else { return };
                let Some(name) = dotted_name(callee).filter(|name| !name.contains('.')) else { return };
                let Some(binding) = references.get(&callee_start(callee)).and_then(|reference| reference.resolved.as_ref()) else { return };
                let Some(pair) = pairs.iter().find(|pair| pair.setter == binding.declaration.start_offset()) else { return };
                if covers(&component.span, &binding.declaration) && !guarded(above, pair, &references) {
                    found.push(RuleMatch::at(node.span, fill(&self.0, &name)));
                }
            });
        }
        sort_by_start(&mut found);
        found
    }
}

fn callee_start(callee: &SyntaxNode) -> usize {
    first_leaf(callee).map_or(0, |leaf| leaf.span.start_offset())
}

/// Whether an `if` above the call reads the value the setter sets.
fn guarded(above: &[&SyntaxNode], pair: &StatePair, references: &References<'_>) -> bool {
    let Some(value) = pair.value else { return false };
    above.iter().filter(|node| node.kind == "ifStatement").any(|node| {
        node.children.iter().find(|child| child.kind == "expressionSequence").is_some_and(|condition| {
            leaves(condition).into_iter().any(|leaf| {
                references.get(&leaf.span.start_offset()).and_then(|reference| reference.resolved.as_ref()).is_some_and(|binding| binding.declaration.start_offset() == value)
            })
        })
    })
}

/// Reports a state value that a function mutates and then passes to the setter of that state, at
/// the mutation. The message carries `{value}`, the name of the state.
#[derive(Debug, Clone)]
pub struct MutatedStateCheck(pub String);

impl ViewedCheck for MutatedStateCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let imports = react_imports(root);
        let pairs: Vec<StatePair> = state_pairs(root, &imports).into_iter().filter(|pair| pair.value.is_some()).collect();
        if pairs.is_empty() {
            return Vec::new();
        }
        let references = references(view);
        let mut found = Vec::new();
        for (function, _) in functions(root) {
            found.extend(self.in_function(function, &pairs, &references));
        }
        sort_by_start(&mut found);
        found
    }
}

/// What a function does with one state: where it mutates the value and where it passes it on.
#[derive(Default)]
struct Uses {
    mutations: Vec<Span>,
    passes: Vec<usize>,
}

impl MutatedStateCheck {
    fn in_function(&self, function: &SyntaxNode, pairs: &[StatePair], references: &References<'_>) -> Vec<RuleMatch> {
        let mut uses: Vec<Uses> = pairs.iter().map(|_| Uses::default()).collect();
        walk_shallow(&body_roots(function), &mut |node, _| {
            for (index, pair) in pairs.iter().enumerate() {
                if let Some(span) = mutation(node, pair, references) {
                    uses[index].mutations.push(span);
                }
                if passes_value(node, pair, references) {
                    uses[index].passes.push(node.span.end_offset());
                }
            }
        });
        let mut found = Vec::new();
        for (pair, used) in pairs.iter().zip(&uses) {
            for span in used.mutations.iter().filter(|span| used.passes.iter().any(|end| *end >= span.end_offset())) {
                found.push(RuleMatch::at(*span, fill(&self.0, &name_at(pair, references))));
            }
        }
        found
    }
}

fn name_at(pair: &StatePair, references: &References<'_>) -> String {
    references
        .values()
        .find(|reference| reference.resolved.as_ref().is_some_and(|binding| Some(binding.declaration.start_offset()) == pair.value))
        .map_or_else(String::new, |reference| reference.name.clone())
}

/// The root name of `a.b[0].c`, when the expression is only member accesses over a name.
fn member_root(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = expression;
    loop {
        match current.children.as_slice() {
            [inner, access, ..] if matches!(access.kind.as_str(), "'.'" | "'?.'" | "'['") => current = inner,
            [_] | [] => return first_leaf(current).filter(|leaf| leaf.kind == "Identifier").map(|_| current),
            _ => return None,
        }
    }
}

/// Whether the name at the start of `node` is the value of `pair`.
fn is_value(node: &SyntaxNode, pair: &StatePair, references: &References<'_>) -> bool {
    binding_of(node, references).is_some() && binding_of(node, references) == pair.value
}

/// The span of a mutation of the value of `pair` that `node` is: a mutating method called on it or
/// on a member of it, or an assignment to a member of it.
fn mutation(node: &SyntaxNode, pair: &StatePair, references: &References<'_>) -> Option<Span> {
    if let Some((callee, _)) = call_parts(node) {
        let (object, member) = member_of(callee)?;
        let target = if object.children.len() > 1 { member_root(object)? } else { object };
        return (MUTATORS.contains(&member.as_str()) && is_value(target, pair, references)).then_some(node.span);
    }
    let [target, operator, _] = node.children.as_slice() else { return None };
    let assigns = matches!(operator.kind.as_str(), "'='" | "assignmentOperator") && target.children.len() > 1;
    (node.kind == "singleExpression" && assigns && is_value(member_root(target)?, pair, references)).then_some(node.span)
}

/// Whether `node` is a call of the setter of `pair` with the value itself, or a call of a method
/// that sorts or fills it in place and returns it, as its argument.
fn passes_value(node: &SyntaxNode, pair: &StatePair, references: &References<'_>) -> bool {
    let Some((callee, arguments)) = call_parts(node) else { return false };
    let Some(name) = dotted_name(callee).filter(|name| !name.contains('.')) else { return false };
    let is_setter = !name.is_empty() && binding_of(callee, references) == Some(pair.setter);
    is_setter && argument_expressions(arguments).into_iter().any(|argument| hands_over(argument, pair, references))
}

fn hands_over(argument: &SyntaxNode, pair: &StatePair, references: &References<'_>) -> bool {
    if argument.children.len() == 1 && text(argument).chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') {
        return is_value(argument, pair, references);
    }
    call_parts(argument).and_then(|(callee, _)| member_of(callee)).is_some_and(|(object, member)| SAME_REFERENCE.contains(&member.as_str()) && object.children.len() <= 1 && is_value(object, pair, references))
}
