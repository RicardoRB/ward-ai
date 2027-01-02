//! A variable that one operand of an expression assigns and another operand reads, where the language does not say
//! which of the two runs first.
//!
//! shortcut: the operands are those of a binary operator other than `&&` and `||`, the arguments and receiver of a
//! call, and the elements of an array, tuple or struct literal; a variable is a plain name, and an operand that
//! binds the name itself reads nothing; upgrade with the scopes when a shadowing the check cannot see is reported.
use super::Found;
use crate::domain::trees::{child, children, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const ARITHMETIC: [&str; 10] = ["'+'", "'-'", "'*'", "'/'", "'%'", "'&'", "'|'", "'^'", "'<<'", "'>>'"];

/// A variable that one operand assigns and another reads, in an order the language leaves open.
pub(crate) fn mixed_read_write_in_expression(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found.sort_by_key(|f| f.span);
    found.dedup_by_key(|f| f.span);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    let operands = unordered_operands(node);
    for (index, operand) in operands.iter().enumerate() {
        let written = writes(operand);
        for reader in operands.iter().enumerate().filter(|(other, _)| *other != index).map(|(_, reader)| reader) {
            found.extend(reads(reader).into_iter().filter(|(spelled, _)| written.contains(spelled)).map(|(_, read)| Found::sure(read.span)));
        }
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The parts of `node` that run in an order the language leaves open.
fn unordered_operands(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    match (node.kind.as_str(), node.children.as_slice()) {
        ("expression", [left, operator, right]) if is_unsequenced(operator) => vec![left, right],
        ("expression", [receiver, dot, _, _, params, _]) if dot.kind == "'.'" && params.kind == "callParams" => {
            std::iter::once(receiver).chain(children(params, "expression")).collect()
        }
        ("expression", [_, open, params, _]) if open.kind == "'('" && params.kind == "callParams" => {
            children(params, "expression").collect()
        }
        ("arrayElements" | "tupleElements", _) => children(node, "expression").collect(),
        ("structExprFields", _) => children(node, "structExprField").collect(),
        _ => Vec::new(),
    }
}

fn is_unsequenced(operator: &SyntaxNode) -> bool {
    operator.kind == "comparisonOperator" || ARITHMETIC.contains(&operator.kind.as_str())
}

/// The names that a part assigns to, outside closures.
fn writes(node: &SyntaxNode) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_writes(node, &mut out);
    out
}

fn collect_writes(node: &SyntaxNode, out: &mut BTreeSet<String>) {
    if node.kind == "closureExpression" {
        return;
    }
    out.extend(assigned_variable(node));
    node.children.iter().for_each(|c| collect_writes(c, out));
}

/// The variable that `node` assigns with `=` or an operator such as `+=`.
fn assigned_variable(node: &SyntaxNode) -> Option<String> {
    let [target, operator, _] = node.children.as_slice() else { return None };
    let assigns = node.kind == "expression" && (operator.kind == "'='" || operator.kind == "compoundAssignOperator");
    assigns.then(|| variable(target)).flatten()
}

/// The name that an expression is made of alone.
fn variable(node: &SyntaxNode) -> Option<String> {
    let target = if node.kind == "expression" && node.children.len() == 1 { &node.children[0] } else { node };
    (target.kind == "pathExpression").then(|| text(target)).filter(|spelled| spelled.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

/// The plain names that a part reads, outside closures, none when the part binds one of them again.
fn reads(node: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    let mut out = Vec::new();
    collect_reads(node, &mut out);
    let mut bound = BTreeSet::new();
    collect_bindings(node, &mut bound);
    out.retain(|(spelled, _)| !bound.contains(spelled));
    out
}

fn collect_reads<'a>(node: &'a SyntaxNode, out: &mut Vec<(String, &'a SyntaxNode)>) {
    match node.kind.as_str() {
        "closureExpression" => {}
        _ if assigned_variable(node).is_some() => node.children[2..].iter().for_each(|c| collect_reads(c, out)),
        "pathExpression" => out.extend(variable(node).map(|spelled| (spelled, node))),
        "structExprField" if node.children.len() == 1 => {
            out.extend(child(node, "identifier").map(|ident| (name(ident), node)));
        }
        _ => node.children.iter().for_each(|c| collect_reads(c, out)),
    }
}

fn collect_bindings(node: &SyntaxNode, out: &mut BTreeSet<String>) {
    if node.kind == "identifierPattern" && let Some(ident) = child(node, "identifier") {
        out.insert(name(ident));
    }
    node.children.iter().for_each(|c| collect_bindings(c, out));
}
