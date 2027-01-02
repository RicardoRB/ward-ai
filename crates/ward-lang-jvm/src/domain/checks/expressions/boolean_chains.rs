//! Long chains of logical operators.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::numbers::operand_types::Operands;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;

const EXPRESSION: &str = "expression";

const LOGICAL: [&str; 5] = ["'&&'", "'||'", "'&'", "'|'", "'^'"];

const SCOPES: [&str; 2] = ["lambdaExpression", "classBody"];

const BITWISE: [&str; 3] = ["'&'", "'|'", "'^'"];

/// The logical operators of an expression. An `&`, `|` or `^` over integers is not one.
fn operators(node: &SyntaxNode, operands: &Operands, argument: bool, bits: bool) -> usize {
    let bitwise = node.children.iter().any(|c| BITWISE.contains(&c.kind.as_str()));
    let grouping = node.kind == "primary" || kid(node, "primary").is_some();
    // In the argument of a call, bit operators over named constants combine flags.
    let mask = bitwise && (bits || operands.integer(node) || (argument && !operands.boolean(node) && operands.flags(node)));
    let bits = mask || (bits && grouping);
    let argument = argument || node.kind == "methodCall";
    node.children
        .iter()
        .map(|c| {
            usize::from(LOGICAL.contains(&c.kind.as_str()) && !(mask && BITWISE.contains(&c.kind.as_str())))
                + if SCOPES.contains(&c.kind.as_str()) {
                    0
                } else {
                    operators(c, operands, argument, bits)
                }
        })
        .sum()
}

fn is_chain(node: &SyntaxNode) -> bool {
    node.kind == EXPRESSION
        && node
            .children
            .iter()
            .any(|c| LOGICAL.contains(&c.kind.as_str()))
}

fn chains(node: &SyntaxNode, operands: &Operands, in_chain: bool, argument: bool, max: usize, found: &mut Vec<Hit>) {
    let chain = is_chain(node);
    if chain && !in_chain {
        let count = operators(node, operands, argument, false);
        if count > max {
            found.push(Hit::with(node.span, count.to_string()));
        }
    }
    let below = chain || (in_chain && !SCOPES.contains(&node.kind.as_str()));
    for child in &node.children {
        let passed = node.kind == "methodCall" || (argument && !SCOPES.contains(&node.kind.as_str()));
        chains(child, operands, below, passed, max, found);
    }
}

/// A chain of logical operators longer than the limit.
pub fn boolean_operators(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let mut found = Vec::new();
        chains(root, &Operands::of(root), false, false, max, &mut found);
        found
    })
}
