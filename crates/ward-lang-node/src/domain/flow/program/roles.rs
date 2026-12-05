//! What the node that holds a use of a name does with it, as 0.12.x's `NodeProgramRoles` and
//! `NodeProgramExpressionRoles` decide it.

use super::super::shapes::is_parenthesized_list;
use super::shapes::{MEMBER_OPERATORS, SINGLE, index_of_token, is_spread};
use crate::domain::syntax::{parts, text};
use std::ptr;
use ward_analysis_api::domain::ir::SyntaxNode;

const PASSING: [&str; 5] = ["??", "||", "&&", "as", "satisfies"];
const UNARY_READS: [&str; 6] = ["typeof", "void", "!", "-", "+", "~"];
const COMPARISONS: [&str; 6] = ["==", "!=", "===", "!==", "<=", ">="];
const CONDITIONS: [&str; 5] = ["ifStatement", "whileStatement", "doStatement", "expressionStatement", "templateStringAtom"];

/// The role of a value in the node that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Member,
    Pass,
    Consumed,
    Callee,
    Argument,
    Initializer,
    Iterable,
    Element,
    Mutation,
    Reject,
}

/// The role of `child` in `parent`.
pub(super) fn role_of(parent: &SyntaxNode, child: &SyntaxNode) -> Role {
    let inner = parts(parent);
    match parent.kind.as_str() {
        SINGLE => expression_role(&inner, child),
        "expressionSequence" => {
            if inner.len() == 1 {
                Role::Pass
            } else {
                Role::Reject
            }
        }
        "argument" => unless_spread(parent, Role::Argument),
        "variableDeclaration" => declaration_role(&inner, child),
        "arrayElement" => unless_spread(parent, Role::Element),
        "propertyAssignment" => {
            if inner.last().is_some_and(|last| ptr::eq(*last, child)) {
                Role::Element
            } else {
                Role::Reject
            }
        }
        "iterationStatement" => loop_role(&inner, child),
        kind if CONDITIONS.contains(&kind) => Role::Consumed,
        _ => Role::Reject,
    }
}

fn unless_spread(parent: &SyntaxNode, role: Role) -> Role {
    if is_spread(parent) { Role::Reject } else { role }
}

fn declaration_role(inner: &[&SyntaxNode], child: &SyntaxNode) -> Role {
    let initializer = inner.len() >= 2
        && ptr::eq(inner[inner.len() - 1], child)
        && text(inner[inner.len() - 2]) == "=";
    if initializer { Role::Initializer } else { Role::Reject }
}

fn loop_role(inner: &[&SyntaxNode], child: &SyntaxNode) -> Role {
    let Some(of) = index_of_token(inner, "of") else {
        return Role::Consumed;
    };
    let position = inner.iter().position(|part| ptr::eq(*part, child));
    if position.is_some_and(|at| at > of) { Role::Iterable } else { Role::Reject }
}

fn expression_role(inner: &[&SyntaxNode], child: &SyntaxNode) -> Role {
    match inner.len() {
        2 if ptr::eq(inner[0], child) => suffix_role(inner),
        2 => prefix_role(inner),
        3 => binary_role(inner, child),
        4 => {
            if ptr::eq(inner[0], child) && text(inner[1]) == "[" {
                Role::Member
            } else {
                Role::Consumed
            }
        }
        5 => {
            if ptr::eq(inner[0], child) {
                Role::Consumed
            } else {
                Role::Pass
            }
        }
        _ => Role::Reject,
    }
}

fn suffix_role(inner: &[&SyntaxNode]) -> Role {
    let suffix = inner[1];
    if suffix.kind == "arguments" || is_parenthesized_list(suffix) {
        return Role::Callee;
    }
    match text(suffix).as_str() {
        "++" | "--" => Role::Mutation,
        "!" => Role::Pass,
        _ => Role::Reject,
    }
}

fn prefix_role(inner: &[&SyntaxNode]) -> Role {
    let operator = text(inner[0]);
    match operator.as_str() {
        "await" => Role::Pass,
        "delete" | "++" | "--" => Role::Mutation,
        other if UNARY_READS.contains(&other) => Role::Consumed,
        _ => Role::Reject,
    }
}

fn binary_role(inner: &[&SyntaxNode], child: &SyntaxNode) -> Role {
    let operator = text(inner[1]);
    if text(inner[0]) == "(" {
        return Role::Pass;
    }
    if operator.ends_with('=') && !COMPARISONS.contains(&operator.as_str()) {
        return if ptr::eq(inner[0], child) { Role::Mutation } else { Role::Reject };
    }
    if MEMBER_OPERATORS.contains(&operator.as_str()) {
        return if ptr::eq(inner[0], child) { Role::Member } else { Role::Reject };
    }
    if PASSING.contains(&operator.as_str()) { Role::Pass } else { Role::Consumed }
}
