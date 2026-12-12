//! The two branches of an `if` that open or end with the same statement.
use super::Found;
use super::operands::code;
use crate::domain::trees::{leaves, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Every `if`/`else` of two blocks whose last statements, or first statements, are the same call.
pub(super) fn branches_sharing_code(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "ifExpression"
        && let Some(found_here) = shared(node)
    {
        found.push(found_here);
    }
    node.children.iter().for_each(|child| visit(child, found));
}

fn shared(node: &SyntaxNode) -> Option<Found> {
    let parts = code(node);
    let [_, condition, then, otherwise, last] = parts.as_slice() else { return None };
    if otherwise.kind != "'else'" || then.kind != "blockExpression" || last.kind != "blockExpression" {
        return None;
    }
    let (first, second) = (statements(then), statements(last));
    if first.is_empty() || second.is_empty() || first.iter().map(|s| text(s)).eq(second.iter().map(|s| text(s))) {
        return None;
    }
    let locals: BTreeSet<String> = bound_names(&first).union(&bound_names(&second)).cloned().collect();
    let condition_names = names(condition);
    let ends = first.last().zip(second.last()).filter(|(a, b)| same_call(a, b) && free_of(a, &locals));
    let starts = first.first().zip(second.first()).filter(|(a, b)| same_call(a, b) && free_of(a, &condition_names));
    ends.map(|(end, _)| Found::sure(end.span)).or_else(|| starts.map(|(start, _)| Found::unsure(start.span)))
}

/// The statements of a block, comments left out.
fn statements(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(list) = block.children.iter().find(|c| c.kind == "statements") else { return Vec::new() };
    code(list)
}

/// Two statements that are the same call written as a statement, with a semicolon.
fn same_call(a: &SyntaxNode, b: &SyntaxNode) -> bool {
    call_statement(a) && text(a) == text(b)
}

fn call_statement(statement: &SyntaxNode) -> bool {
    let kinds = |node: &SyntaxNode| node.children.iter().map(|c| c.kind.clone()).collect::<Vec<_>>();
    let Some(inner) = statement.children.first().filter(|_| statement.children.len() == 1) else { return false };
    inner.kind == "expressionStatement"
        && kinds(inner).last().is_some_and(|k| k == "';'")
        && inner.children.first().is_some_and(|e| text(e).contains('('))
}

/// The names a `let` statement of the branch declares.
fn bound_names(statements: &[&SyntaxNode]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for statement in statements {
        if let Some(declaration) = statement.children.first().filter(|c| c.kind == "letStatement") {
            let pattern: Vec<&SyntaxNode> = declaration.children.iter().skip(1).take_while(|c| c.kind != "'='" && c.kind != "';'").collect();
            pattern.iter().for_each(|part| found.extend(names(part)));
        }
    }
    found
}

fn names(node: &SyntaxNode) -> BTreeSet<String> {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().filter(|l| l.kind == "NON_KEYWORD_IDENTIFIER").map(|l| text(l)).collect()
}

/// Whether the statement mentions none of the names.
fn free_of(statement: &SyntaxNode, taken: &BTreeSet<String>) -> bool {
    names(statement).is_disjoint(taken)
}
