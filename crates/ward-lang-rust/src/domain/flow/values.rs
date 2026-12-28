//! The values a body gives without a `return` and the names they bind: the expressions that end a
//! function or a `let` value, through `if`, block and `match`, and the names of each `match` arm
//! (#1372).

use super::body::{diverging_macro, label_of, offsets};
use super::outcomes::pattern_half;
use super::results::{Variables, unwrapped};
use crate::domain::trees::{child, find, is_token, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{ERROR_VALUE, FlowSite, FlowSiteKind, Span, SyntaxNode};

/// The kind of the node of a value and the pattern it binds.
pub(super) const BOUND: &str = "boundValue";
/// The kind of the value of a [`BOUND`] node made of the expressions one half comes from.
pub(super) const JOINED: &str = "joinedValues";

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

/// The nodes that bind the names of the arm `pattern` to the `subject` of the `match` at `keyword`,
/// the elements of a tuple one by one.
pub(super) fn arm_bindings(
    keyword: Span,
    subject: &SyntaxNode,
    pattern: &SyntaxNode,
    variables: &Variables,
) -> Vec<SyntaxNode> {
    tuple_parts(subject, pattern).map_or_else(
        || arm_binding(keyword, subject, pattern, variables).into_iter().collect(),
        |parts| parts.iter().filter_map(|(value, part)| arm_binding(keyword, value, part, variables)).collect(),
    )
}

/// The node that binds the names of the arm `pattern` to the `subject` of the `match` at `keyword`,
/// or none when it binds no name, or none that can be untrusted. A pattern of one half of a result
/// binds what that half comes from.
fn arm_binding(
    keyword: Span,
    subject: &SyntaxNode,
    pattern: &SyntaxNode,
    variables: &Variables,
) -> Option<SyntaxNode> {
    find(pattern, "identifierPattern")?;
    if variables.vouched(subject, keyword) {
        return None;
    }
    let Some(half) = pattern_half(pattern) else {
        return Some(binding(joined(keyword, pattern.span)?, subject, pattern));
    };
    // the error value of a variable whose writes are not known cannot be told from its success value
    let named = unwrapped(subject).children.iter().all(|c| c.kind == "pathExpression");
    if half == ERROR_VALUE && named && !variables.knows(&text(unwrapped(subject))) {
        return None;
    }
    let sources: Vec<SyntaxNode> = variables
        .sources(subject, half)
        .iter()
        .filter(|source| source.value)
        .map(|source| taken(source.half, source.node))
        .collect();
    // the write goes where the node starts, which has to be before the sources of the values
    let first = sources
        .iter()
        .filter_map(|source| variables.kept_from(source.span))
        .chain([keyword])
        .min_by_key(Span::start_offset)?;
    let last = sources.iter().map(|source| source.span).chain([pattern.span]).max_by_key(Span::end_offset)?;
    let span = joined(first, last)?;
    let mut value = SyntaxNode::leaf(JOINED, joined(first, keyword).unwrap_or(first));
    (!sources.is_empty()).then(|| {
        value.children = sources.into();
        binding(span, &value, pattern)
    })
}

/// The elements of a tuple subject with those of the tuple pattern that matches it.
fn tuple_parts<'a>(subject: &'a SyntaxNode, pattern: &'a SyntaxNode) -> Option<Vec<(&'a SyntaxNode, &'a SyntaxNode)>> {
    let values: Vec<&SyntaxNode> = child(subject, "tupleElements")?.children.iter().filter(|c| c.kind == "expression").collect();
    let patterns: Vec<&SyntaxNode> = child(find(pattern, "tuplePattern")?, "tuplePatternItems")?
        .children
        .iter()
        .filter(|c| c.kind == "pattern")
        .collect();
    (patterns.len() == values.len()).then(|| values.into_iter().zip(patterns).collect())
}

/// The node of an expression of which the `half` is taken.
fn taken(half: &'static str, source: &SyntaxNode) -> SyntaxNode {
    let mut node = SyntaxNode::leaf(half, source.span);
    node.children = vec![source.clone()].into();
    node
}

/// A call site that marks `span` for the engine.
pub(super) fn marker(name: &str, span: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: Default::default(),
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
