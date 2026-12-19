//! The check of a Vue ref used as an operand: the ref object stands where its value was meant.

use super::support::{ViewedCheck, child, code};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess};
use ward_analysis_engine::domain::check::{ScopeView, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The functions of `vue` that return a ref.
const REF_MAKERS: [&str; 5] = ["ref", "shallowRef", "computed", "customRef", "toRef"];

/// The operators that read both of their operands as values.
const VALUE_OPERATORS: [&str; 18] = ["+", "-", "*", "/", "%", "**", "<", ">", "<=", ">=", "<<", ">>", ">>>", "&", "|", "^", "&&", "||"];

/// The operators that compare, which only a comparison with a literal makes a mistake of.
const EQUALITY: [&str; 4] = ["==", "===", "!=", "!=="];

/// The operators that read their single operand as a value.
const PREFIX: [&str; 6] = ["!", "-", "+", "~", "++", "--"];

/// Reports a name bound to the result of `ref()`, `computed()` and the like, imported from `vue`,
/// where the operator, the condition or the update reads the ref itself, not its `.value`.
#[derive(Debug, Clone)]
pub struct VueRefOperandCheck {
    message: String,
}

impl VueRefOperandCheck {
    /// The check, with the message of a finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn token(node: &SyntaxNode) -> Option<&str> {
    if node.children.is_empty() {
        return Some(leaf_text(node));
    }
    (node.kind == "assignmentOperator").then(|| node.children.first().map(leaf_text)).flatten()
}

/// Whether the operator expression `parent` reads the operand at `at` as a value.
fn reads_as_value(parent: &SyntaxNode, at: usize) -> bool {
    let parts: Vec<&SyntaxNode> = code(parent);
    let words: Vec<Option<&str>> = parts.iter().map(|part| token(part)).collect();
    match (parts.len(), at) {
        (2, 0) => matches!(words[1], Some("++" | "--")),
        (2, 1) => words[0].is_some_and(|word| PREFIX.contains(&word)),
        (3, 0 | 2) => {
            let operator = words[1].unwrap_or_default();
            let other = parts[2 - at];
            VALUE_OPERATORS.contains(&operator)
                || (parent.children.get(1).is_some_and(|node| node.kind == "assignmentOperator") && at == 0 && operator != "=")
                || (EQUALITY.contains(&operator) && child(other, "literal").is_some())
        }
        (5, 0) => words[1] == Some("?"),
        _ => false,
    }
}

/// Whether the identifier whose ancestors are `ancestors` is an operand that reads the ref itself.
fn is_operand(ancestors: &[&SyntaxNode]) -> bool {
    let Some(at) = ancestors.iter().rposition(|node| node.kind == "singleExpression") else {
        return false;
    };
    let Some(parent) = at.checked_sub(1).and_then(|up| ancestors.get(up)) else {
        return false;
    };
    let operand = ancestors[at];
    // the expression must be the name alone: `count`, not the object of `count.value`
    if leaves(operand).len() != 1 {
        return false;
    }
    match parent.kind.as_str() {
        "singleExpression" => parent.children.iter().position(|part| std::ptr::eq(part, operand)).is_some_and(|index| reads_as_value(parent, index)),
        "expressionSequence" => {
            parent.children.len() == 1
                && at.checked_sub(2).and_then(|up| ancestors.get(up)).is_some_and(|owner| matches!(owner.kind.as_str(), "ifStatement" | "whileStatement" | "doStatement"))
        }
        _ => false,
    }
}

/// The start offset of the identifier a declaration binds, when it binds one name.
fn declared_name(declaration: &SyntaxNode) -> Option<usize> {
    let target = declaration.children.first()?;
    let names: Vec<&SyntaxNode> = leaves(target);
    let [name] = names.as_slice() else {
        return None;
    };
    (name.kind == "Identifier").then(|| name.span.start_offset())
}

/// The start offset of the name a `ref(...)`-like call is made with.
fn callee_offset(init: &SyntaxNode) -> Option<usize> {
    let call = init.children.as_slice();
    let [callee, arguments] = call else {
        return None;
    };
    (arguments.kind == "arguments").then_some(())?;
    let names = leaves(callee);
    let [name] = names.as_slice() else {
        return None;
    };
    Some(name.span.start_offset())
}

impl ViewedCheck for VueRefOperandCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let makers: BTreeSet<usize> = scopes
            .references()
            .iter()
            .filter(|reference| {
                reference.resolved.as_ref().is_some_and(|binding| {
                    binding.kind == BindingKind::Import && binding.origin.as_ref().is_some_and(|origin| origin.specifier == "vue" && REF_MAKERS.contains(&origin.member.as_str()))
                })
            })
            .map(|reference| reference.span.start_offset())
            .collect();
        if makers.is_empty() {
            return Vec::new();
        }
        let declared: BTreeSet<usize> = visits(root, &|kind| kind == "variableDeclaration")
            .into_iter()
            .filter_map(|visit| {
                let init = visit.node.children.iter().rev().find(|part| part.kind == "singleExpression")?;
                makers.contains(&callee_offset(init)?).then(|| declared_name(visit.node)).flatten()
            })
            .collect();
        let identifiers: BTreeMap<usize, Vec<&SyntaxNode>> = visits(root, &|kind| kind == "Identifier")
            .into_iter()
            .map(|visit| (visit.node.span.start_offset(), visit.ancestors))
            .collect();
        scopes
            .bindings()
            .into_iter()
            .filter(|binding| matches!(binding.kind, BindingKind::Variable | BindingKind::Constant) && declared.contains(&binding.declaration.start_offset()))
            .flat_map(|binding| scopes.uses_of(binding))
            .filter(|reference| reference.access != ReferenceAccess::Delete)
            .filter(|reference| identifiers.get(&reference.span.start_offset()).is_some_and(|ancestors| is_operand(ancestors)))
            .map(|reference| RuleMatch::at(reference.span, self.message.clone()))
            .collect()
    }
}
