//! What the class-level design checks measure: the cyclomatic complexity of each method, which
//! methods are accessors, and how tightly the methods of a class share its fields.
use crate::domain::checks::jnodes::{members_of, name};
use crate::domain::checks::members::{CONSTRUCTOR, FIELD, METHOD};
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const DECISIONS: [&str; 6] = ["if", "for", "while", "do", "case", "catch"];
const BOOLEAN_OPERATORS: [&str; 2] = ["&&", "||"];
const CONDITIONS: [&str; 2] = ["parExpression", "forControl"];
const TERNARY_MARK: usize = 1;

/// The cyclomatic complexity of a method or constructor: one plus its decision points. As in PMD,
/// `&&` and `||` count only inside the condition of a statement or a ternary.
#[must_use]
pub fn complexity(callable: &SyntaxNode) -> usize {
    1 + decisions(callable, false)
}

/// Whether a method is a getter, an is-method with no parameters, or a setter.
#[must_use]
pub fn is_accessor(method: &SyntaxNode) -> bool {
    let written = name(method);
    let parameters = parameter_count(method);
    ((written.starts_with("get") || written.starts_with("is")) && parameters == 0)
        || (written.starts_with("set") && parameters == 1)
}

/// The number of formal parameters a method or constructor declares.
#[must_use]
pub fn parameter_count(callable: &SyntaxNode) -> usize {
    all_descendants(callable)
        .iter()
        .filter(|node| node.kind == "formalParameter")
        .count()
}

/// The identifiers below a node, as their text.
#[must_use]
pub fn identifiers(node: &SyntaxNode) -> Vec<String> {
    all_descendants(node)
        .into_iter()
        .filter(|child| child.kind == "identifier")
        .map(text)
        .collect()
}

/// The sum of the complexity of the methods and constructors of a class.
#[must_use]
pub fn weighted_methods(class: &SyntaxNode) -> usize {
    members_of(class)
        .iter()
        .filter(|m| m.node.kind == METHOD || m.node.kind == CONSTRUCTOR)
        .map(|m| complexity(m.node))
        .sum()
}

fn is_expression(node: &SyntaxNode) -> bool {
    node.kind == "expression"
}

fn is_ternary(node: &SyntaxNode) -> bool {
    is_expression(node)
        && node
            .children
            .get(TERNARY_MARK)
            .is_some_and(|mark| text(mark) == "?")
}

fn decisions(node: &SyntaxNode, condition: bool) -> usize {
    let ternary = is_ternary(node);
    node.children
        .iter()
        .enumerate()
        .filter(|(_, child)| child.kind != "classDeclaration")
        .map(|(index, child)| {
            if child.children.is_empty() {
                leaf_decision(node, child, condition)
            } else {
                let inside = condition
                    || CONDITIONS.contains(&child.kind.as_str())
                    || (ternary && index == 0);
                decisions(child, inside)
            }
        })
        .sum()
}

fn leaf_decision(parent: &SyntaxNode, leaf: &SyntaxNode, condition: bool) -> usize {
    let written = text(leaf);
    let conditional = written == "?" && is_expression(parent);
    let operator = condition && BOOLEAN_OPERATORS.contains(&written.as_str());
    usize::from(DECISIONS.contains(&written.as_str()) || conditional || operator)
}

/// The share of method pairs of a class that use a common field of it; a class with fewer than
/// two methods has no pairs, and its cohesion is zero.
#[must_use]
pub fn cohesion(class: &SyntaxNode) -> f64 {
    let members = members_of(class);
    let fields: BTreeSet<String> = members
        .iter()
        .filter(|m| m.node.kind == FIELD)
        .flat_map(|m| crate::domain::checks::jnodes::field_names(m.node))
        .collect();
    let usage: Vec<BTreeSet<String>> = members
        .iter()
        .filter(|m| m.node.kind == METHOD)
        .map(|m| {
            identifiers(m.node)
                .into_iter()
                .filter(|id| fields.contains(id))
                .collect()
        })
        .collect();
    let pairs = usage.len() * usage.len().saturating_sub(1) / 2;
    if pairs == 0 {
        return 0.0;
    }
    let shared = usage
        .iter()
        .enumerate()
        .flat_map(|(first, left)| usage[first + 1..].iter().map(move |right| (left, right)))
        .filter(|(left, right)| !left.is_disjoint(right))
        .count();
    shared as f64 / pairs as f64
}
