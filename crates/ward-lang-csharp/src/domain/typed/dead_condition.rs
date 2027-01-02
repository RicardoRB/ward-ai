//! `dead-conditional-code`: a null check whose answer an earlier line of the method already
//! fixes. Two cases, both for a variable that nothing assigns, passes by `ref`, `out` or `in`, or
//! takes the address of, so its value cannot change: a local that starts as a newly created
//! object, a string or an array and is later compared with null, and a variable that an earlier
//! `if (x == null)` followed by a `return`, `throw`, `break` or `continue` has proven not null,
//! compared with null again by a later statement of the same block. The type of the variable must
//! be known, so a file without type facts reports nothing.

use super::body_locals::{Role, Use, Variable, block_of, methods, scopes_of, variables};
use super::library::core;
use crate::domain::syntax::{child, contains, has_token, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("dead-conditional-code", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "object_creation_expression", "parameter", "local_variable_declarator", "identifier"];

/// A comparison of a variable with `null`: the node of the comparison and whether it asks for null.
struct NullTest<'a> {
    node: &'a SyntaxNode,
    is_null: bool,
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found = Vec::new();
    for method in methods(root) {
        let Some(block) = block_of(method) else { continue };
        let all = variables(method, &scopes);
        for variable in all.iter().filter(|v| !v.writes() && types.type_of(&v.ident.span).is_some()) {
            let tests: Vec<NullTest<'_>> = variable.uses.iter().filter_map(null_test).collect();
            if tests.is_empty() {
                continue;
            }
            if starts_not_null(variable, types) {
                found.extend(tests.iter().map(|t| t.node.span));
            } else {
                found.extend(repeated_after_guard(block, &tests));
            }
        }
    }
    found
}

/// `x == null`, `x != null`, `x is null` or `x is not null`.
fn null_test<'a>(use_: &Use<'a>) -> Option<NullTest<'a>> {
    if use_.role != Role::Other || use_.captured {
        return None;
    }
    let node = use_.parent;
    let [left, op, right] = node.children.as_slice() else { return None };
    let operator = text(op);
    let first = left.span == use_.top.span;
    match operator.as_str() {
        "==" | "!=" if (first && text(right) == "null") || (!first && text(left) == "null" && right.span == use_.top.span) => Some(NullTest { node, is_null: operator == "==" }),
        "is" if first && text(right) == "null" => Some(NullTest { node, is_null: true }),
        "is" if first && text(right) == "notnull" => Some(NullTest { node, is_null: false }),
        _ => None,
    }
}

/// Whether the local is first set to a newly created object, string or array.
fn starts_not_null(variable: &Variable<'_>, types: &UnitTypeFacts) -> bool {
    let Some(init) = variable.init else { return false };
    match init.kind.as_str() {
        "object_creation_expression" => types.type_of(&init.span).is_some_and(|t| t.name != "System.Nullable"),
        "array_creation_expression" | "interpolated_regular_string" | "interpolated_verbatim_string" => true,
        "literal" => text(init).starts_with('"'),
        _ => false,
    }
}

/// The tests that lie in a statement after an `if` that returns or throws when the variable is null.
fn repeated_after_guard(node: &SyntaxNode, tests: &[NullTest<'_>]) -> Vec<Span> {
    let mut found = Vec::new();
    visit_lists(node, tests, &mut found);
    found
}

fn visit_lists(node: &SyntaxNode, tests: &[NullTest<'_>], found: &mut Vec<Span>) {
    if node.kind == "statement_list" {
        for (index, statement) in node.children.iter().enumerate() {
            if guards(statement, tests) {
                let later = &node.children[index + 1..];
                found.extend(tests.iter().filter(|t| later.iter().any(|s| contains(&s.span, &t.node.span))).map(|t| t.node.span));
            }
        }
    }
    node.children.iter().for_each(|c| visit_lists(c, tests, found));
}

/// An `if` with no `else` whose condition is one of the null checks of the variable and whose branch always leaves.
fn guards(statement: &SyntaxNode, tests: &[NullTest<'_>]) -> bool {
    let Some(branch) = if_without_else(statement) else { return false };
    let Some(body) = branch.children.last() else { return false };
    child(branch, "boolean_expression").and_then(|c| c.children.first()).map(core).is_some_and(|c| tests.iter().any(|t| t.is_null && t.node.span == c.span)) && leaves(body)
}

fn if_without_else(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match (statement.kind.as_str(), statement.children.as_slice()) {
        ("if_statement", _) => (!has_token(statement, "else")).then_some(statement),
        ("statement" | "embedded_statement" | "selection_statement", [only]) => if_without_else(only),
        _ => None,
    }
}

/// Whether the branch always ends in a return, a throw, a break or a continue.
fn leaves(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "return_statement" | "break_statement" | "continue_statement" | "goto_statement" => true,
        "expression_statement" => text(node).starts_with("throw"),
        "block" | "statement_list" | "embedded_statement" | "statement" | "jump_statement" => node.children.iter().rev().find(|c| !c.children.is_empty()).is_some_and(leaves),
        _ => false,
    }
}
