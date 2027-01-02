//! `hash-code-combine-preferred`: a `GetHashCode` override that mixes the hash codes of several
//! values by hand, with `^`, `+` and `*` on constants, in one expression or in a local it builds
//! up and returns. `HashCode.Combine` does the same for up to eight values, but only when every
//! framework the project targets has `System.HashCode`; an unknown target gives no finding.

use super::library::core;
use super::project::core3_or_later;
use super::tree::type_declarations;
use crate::domain::syntax::{child, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("hash-code-combine-preferred", (KINDS, &[FactKind::Type], find)),
];

/// How many values `HashCode.Combine` takes.
const MIN_COMBINED: usize = 2;
const MAX_COMBINED: usize = 8;

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if !core3_or_later(types) {
        return Vec::new();
    }
    type_declarations(root)
        .iter()
        .flat_map(|decl| decl.members.iter())
        .filter(|m| m.mods.contains("override") && m.body.kind == "method_declaration" && name_text(child(m.body, "member_name").unwrap_or(m.body)) == "GetHashCode")
        .filter(|m| child(m.body, "parameter_list").is_none())
        .filter(|m| combined(m.body))
        .map(|m| m.body.span)
        .collect()
}

/// Whether the method body is one mix of 2 to 8 hash codes.
fn combined(method: &SyntaxNode) -> bool {
    let Some(body) = child(method, "method_body") else { return false };
    let count = match body.children.as_slice() {
        [arrow, expression, _] if text(arrow) == "=>" => leaves(expression, None),
        [block] if block.kind == "block" => block_leaves(block),
        _ => None,
    };
    count.is_some_and(|n| (MIN_COMBINED..=MAX_COMBINED).contains(&n))
}

/// `return <mix>;` alone, or `var h = <int>; h = <mix with h>; ...; return h;`.
fn block_leaves(block: &SyntaxNode) -> Option<usize> {
    let statements = statements(block);
    match statements.as_slice() {
        [only] => leaves(returned(only)?, None),
        [first, middle @ .., last] => {
            let local = declared_local(first)?;
            if text(returned(last)?) != local || middle.is_empty() {
                return None;
            }
            middle.iter().try_fold(0, |sum, s| Some(sum + leaves(assigned(s, &local)?, Some(&local))?))
        }
        [] => None,
    }
}

fn statements(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(list) = child(block, "statement_list") else { return Vec::new() };
    list.children.iter().filter_map(|s| innermost(s)).collect()
}

/// The statement under the `statement` and `embedded_statement` wrappers.
fn innermost(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [only] if matches!(node.kind.as_str(), "statement" | "embedded_statement") => innermost(only),
        _ if node.kind == "statement" || node.kind == "embedded_statement" => None,
        _ => Some(node),
    }
}

fn returned(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let ret = crate::domain::syntax::sole_descendant(statement, "return_statement")?;
    match ret.children.as_slice() {
        [_, value, _] => Some(value),
        _ => None,
    }
}

/// The name of the local that `int h = <integer>;` declares.
fn declared_local(statement: &SyntaxNode) -> Option<String> {
    let declaration = child(child(statement, "declaration_statement").unwrap_or(statement), "local_variable_declaration")?;
    let declarator = child(declaration, "local_variable_declarator")?;
    let init = child(declarator, "local_variable_initializer")?;
    (leaves(init, None) == Some(0) && text(core(init)).chars().all(|c| c.is_ascii_digit())).then(|| name_text(declarator))
}

/// The right side of `h = ...;`.
fn assigned<'a>(statement: &'a SyntaxNode, local: &str) -> Option<&'a SyntaxNode> {
    let expression = child(statement, "expression_statement").unwrap_or(statement);
    let assignment = crate::domain::syntax::sole_descendant(child(expression, "statement_expression")?, "expression")?;
    match assignment.children.as_slice() {
        [target, op, value] if op.kind == "assignment_operator" && text(op) == "=" && text(target) == local => Some(value),
        _ => None,
    }
}

/// How many `x.GetHashCode()` calls the expression mixes, when it is made of nothing else but
/// integer constants, `local`, parentheses, `unchecked` and the operators `^`, `+` and `*`.
fn leaves(node: &SyntaxNode, local: Option<&str>) -> Option<usize> {
    let node = core(node);
    match node.children.as_slice() {
        [left, op, right] if node.kind != "parenthesized_expression" && matches!(text(op).as_str(), "^" | "+" | "*") => Some(leaves(left, local)? + leaves(right, local)?),
        [open, inner, close] if node.kind == "parenthesized_expression" && text(open) == "(" && text(close) == ")" => leaves(inner, local),
        [_, _, inner, _] if node.kind == "unchecked_expression" => leaves(inner, local),
        [callee, open, close] if text(open) == "(" && text(close) == ")" && is_hash_call(callee) => Some(1),
        [] if text(node).chars().all(|c| c.is_ascii_digit()) && !text(node).is_empty() => Some(0),
        [] if local.is_some_and(|l| text(node) == l) => Some(0),
        [only] => leaves(only, local),
        _ => None,
    }
}

fn is_hash_call(callee: &SyntaxNode) -> bool {
    matches!(callee.children.as_slice(), [_, dot, name] if text(dot) == "." && text(name) == "GetHashCode")
}
