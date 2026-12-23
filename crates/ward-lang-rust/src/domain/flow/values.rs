//! The values a body gives without a `return` and the names they bind: the expressions that end a
//! function or a `let` value, through `if`, block and `match`, and the names of each `match` arm
//! (#1372).

use super::body::{diverging_macro, label_of, offsets};
use super::outcomes::pattern_half;
use crate::domain::trees::{child, find, is_token, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode};

/// The kind of the node of a value and the pattern it binds.
pub(super) const BOUND: &str = "boundValue";

/// What the value of an expression, by its offsets, is used for once it is computed.
pub(super) type Leaves = HashMap<(usize, usize), Use>;

pub(super) enum Use {
    Returned,
    Bound(SyntaxNode),
}

/// A call kept in a variable, and where its `let` starts.
pub(super) type Stored = (Span, SyntaxNode);

/// The calls kept by a `let` in a variable that can be taken again where it is matched: neither
/// the variable nor a name in the call is `mut` or declared twice in `params` and `body`.
pub(super) fn stored_calls(params: Option<&SyntaxNode>, body: &SyntaxNode) -> HashMap<String, Stored> {
    let mut declared = HashMap::new();
    params.into_iter().chain([body]).for_each(|node| declarations(node, &mut declared));
    let mut found = HashMap::new();
    collect_calls(body, &declared, &mut found);
    found
}

/// How often each name is declared, and whether one of them is `mut`.
fn declarations(node: &SyntaxNode, found: &mut HashMap<String, (usize, bool)>) {
    if node.kind == "identifierPattern"
        && let Some(name) = find(node, "identifier")
    {
        let entry = found.entry(text(name)).or_default();
        entry.0 += 1;
        entry.1 |= node.children.iter().any(|c| is_token(c, "'mut'"));
    }
    node.children.iter().for_each(|c| declarations(c, found));
}

fn collect_calls(node: &SyntaxNode, declared: &HashMap<String, (usize, bool)>, found: &mut HashMap<String, Stored>) {
    if let Some((name, value)) = stored_call(node) {
        let fixed = |name: &str| declared.get(name).is_none_or(|(count, mutable)| *count == 1 && !mutable);
        if fixed(&name) && mentioned(value).iter().all(|name| fixed(name)) {
            found.insert(name, (node.span, value.clone()));
        }
    }
    node.children.iter().for_each(|c| collect_calls(c, declared, found));
}

/// The name and value of a `let` of one plain name to a call.
fn stored_call(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    if node.kind != "letStatement" || child(node, "blockExpression").is_some() {
        return None;
    }
    let name = text(child(node, "patternNoTopAlt")?);
    let at = node.children.iter().position(|p| is_token(p, "'='"))?;
    let value = node.children.get(at + 1)?;
    value.children.last().is_some_and(|last| is_token(last, "')'")).then_some((name, value))
}

fn mentioned(node: &SyntaxNode) -> Vec<String> {
    if node.kind == "identifier" {
        return vec![text(node)];
    }
    node.children.iter().flat_map(mentioned).collect()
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
pub(super) fn arm_binding(
    keyword: Span,
    subject: &SyntaxNode,
    pattern: &SyntaxNode,
    stored: &HashMap<String, Stored>,
) -> Option<SyntaxNode> {
    find(pattern, "identifierPattern")?;
    // a stored result is taken again from its call, as the half the pattern takes
    let call = pattern_half(pattern).and_then(|_| stored.get(&text(subject)));
    // the write goes where the node starts, which has to be before the sources of the value
    let (from, value) = call.map_or((keyword, subject), |(start, value)| (*start, value));
    Some(binding(joined(from, pattern.span)?, value, pattern))
}

/// A call site that marks `span` for the engine.
pub(super) fn marker(name: &str, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.to_owned(),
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
        "loopExpression" => {
            let label = child(last, "loopLabel").or_else(|| child(with_block, "loopLabel")).map(label_of);
            break_values(last, label.as_deref(), false, found);
        }
        _ => found.push(node),
    }
}

/// The values that the `break`s of the loop `node`, named `label`, give it.
fn break_values<'a>(node: &'a SyntaxNode, label: Option<&str>, nested: bool, found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        if part.kind == "closureExpression" || part.kind == "asyncBlockExpression" {
            continue;
        }
        if part.children.first().is_some_and(|first| is_token(first, "'break'")) {
            let target = child(part, "LIFETIME_OR_LABEL").map(text);
            if target.as_deref().map_or(!nested, |target| label == Some(target)) {
                child(part, "expression").into_iter().for_each(|value| values_of(value, found));
            }
        }
        break_values(part, label, nested || part.kind == "loopExpression", found);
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
