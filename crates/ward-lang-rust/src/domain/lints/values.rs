//! The value that a body ends with, through the blocks, branches and arms in its place.
use crate::domain::trees::child;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kinds that only hold the expression in their place.
const WRAPPERS: [&str; 6] =
    ["statement", "expressionStatement", "expression", "expressionWithBlock", "unsafeBlockExpression", "matchArmExpression"];
/// What a wrapper is followed into.
const FOLLOWED: [&str; 6] = [
    "expressionStatement",
    "expressionWithBlock",
    "unsafeBlockExpression",
    "blockExpression",
    "ifExpression",
    "matchExpression",
];

/// Appends what `node` ends with to `found`.
pub(super) fn tails<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    match node.kind.as_str() {
        "blockExpression" => match child(node, "statements").and_then(|s| s.children.last()) {
            Some(last) => tails(last, found),
            None => found.push(node),
        },
        "ifExpression" => node
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "blockExpression" | "ifExpression"))
            .for_each(|branch| tails(branch, found)),
        "matchExpression" => child(node, "matchArms")
            .into_iter()
            .flat_map(|arms| &arms.children)
            .filter(|c| matches!(c.kind.as_str(), "matchArmExpression" | "expression"))
            .for_each(|arm| tails(arm, found)),
        kind if WRAPPERS.contains(&kind) => {
            let inner = node.children.iter().find(|c| {
                FOLLOWED.contains(&c.kind.as_str()) || kind == "matchArmExpression" && c.kind == "expression"
            });
            match inner {
                Some(inner) => tails(inner, found),
                None => found.push(node),
            }
        }
        _ => found.push(node),
    }
}
