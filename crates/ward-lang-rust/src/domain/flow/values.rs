//! The values a body gives without a `return` and the names they bind: the expressions that end a
//! function or a `let` value, through `if`, block and `match`, and the names of each `match` arm
//! (#1372).

use super::body::diverging_macro;
use crate::domain::trees::{child, find, is_token};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, RETURNED_VALUE, Span, SyntaxNode};

/// The kind of the node of a value and the pattern it binds.
pub(super) const BOUND: &str = "boundValue";

/// What the value of an expression, by its offsets, is used for once it is computed.
pub(super) type Leaves = HashMap<(usize, usize), Use>;

pub(super) enum Use {
    Returned,
    Bound(SyntaxNode),
}

/// The values that end the body of a function.
pub(super) fn returned(body: &SyntaxNode) -> Leaves {
    let mut found = Vec::new();
    block_values(body, &mut found);
    found.iter().map(|value| (offsets(value), Use::Returned)).collect()
}

/// Binds the `pattern` of a `let` to each value that ends the block, `if` or `match`
/// that is its `value`; whether there is one.
pub(super) fn bind(leaves: &mut Leaves, value: &SyntaxNode, pattern: &SyntaxNode) -> bool {
    let mut found = Vec::new();
    values_of(value, &mut found);
    for leaf in &found {
        if let Some(span) = joined(pattern.span, leaf.span) {
            leaves.insert(offsets(leaf), Use::Bound(binding(span, leaf, pattern)));
        }
    }
    !found.is_empty()
}

/// The node that binds the names of the arm `pattern` to the `subject` of the `match` at `keyword`,
/// or none when it binds no name.
pub(super) fn arm_binding(keyword: Span, subject: &SyntaxNode, pattern: &SyntaxNode) -> Option<SyntaxNode> {
    find(pattern, "identifierPattern")?;
    Some(binding(joined(keyword, pattern.span)?, subject, pattern))
}

/// The mark of a value returned without `return`.
pub(super) fn returned_mark(span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: RETURNED_VALUE.to_owned(),
        qualifier: String::new(),
        receiver_type: None,
        annotations: Vec::new(),
        arguments: Vec::new(),
        span,
    }
}

fn binding(span: Span, value: &SyntaxNode, pattern: &SyntaxNode) -> SyntaxNode {
    let mut node = SyntaxNode::leaf(BOUND, span);
    node.children = vec![value.clone(), pattern.clone()].into();
    node
}

fn offsets(node: &SyntaxNode) -> (usize, usize) {
    (node.span.start_offset(), node.span.end_offset())
}

fn joined(from: Span, to: Span) -> Option<Span> {
    Span::new(
        from.start_line(),
        from.start_column(),
        to.end_line(),
        to.end_column(),
        from.start_offset(),
        to.end_offset(),
    )
    .ok()
}

/// The expressions that give the value of `node`, without those that only jump away.
fn values_of<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    let with_block = match node.children.as_slice() {
        _ if node.kind == "expressionWithBlock" => node,
        [only] if only.kind == "expressionWithBlock" => only,
        _ if jumps(node) => return,
        _ => return found.push(node),
    };
    let Some(last) = with_block.children.last() else {
        return found.push(node);
    };
    match last.kind.as_str() {
        "blockExpression" => block_values(last, found),
        "unsafeBlockExpression" => child(last, "blockExpression").into_iter().for_each(|b| block_values(b, found)),
        "ifExpression" => if_values(last, found),
        "matchExpression" => arm_values(last, found),
        "expressionWithBlock" => values_of(last, found),
        // the value of a loop is what its `break` gives, which is not followed
        "loopExpression" => {}
        _ => found.push(node),
    }
}

fn jumps(node: &SyntaxNode) -> bool {
    node.children.first().is_some_and(|first| {
        ["'return'", "'break'", "'continue'"].iter().any(|jump| is_token(first, jump))
            || first.kind == "macroInvocation" && diverging_macro(first)
    })
}

fn block_values<'a>(block: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    let Some(last) = child(block, "statements").and_then(|s| s.children.last()) else {
        return;
    };
    match last.kind.as_str() {
        "expression" => values_of(last, found),
        "statement" => {
            let statement = last.children.first().filter(|s| s.kind == "expressionStatement");
            let value = statement.filter(|s| !s.children.last().is_some_and(|c| is_token(c, "';'")));
            value.and_then(|s| s.children.last()).into_iter().for_each(|v| values_of(v, found));
        }
        _ => {}
    }
}

fn if_values<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "blockExpression" => block_values(part, found),
            "ifExpression" => if_values(part, found),
            _ => {}
        }
    }
}

fn arm_values<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    let Some(arms) = child(node, "matchArms") else {
        return;
    };
    let parts = &arms.children;
    for (index, part) in parts.iter().enumerate() {
        if part.kind == "matchArm" {
            let body = &parts[(index + super::body::BODY_AFTER_ARM).min(parts.len() - 1)];
            let body = if body.kind == "matchArmExpression" { body.children.first().unwrap_or(body) } else { body };
            values_of(body, found);
        }
    }
}
