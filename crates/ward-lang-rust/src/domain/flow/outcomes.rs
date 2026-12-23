//! Which calls have their value taken as only one half of a `Result`, its success value or its
//! error value, so that the taint of the other half stays out (#1370, #1372).

use super::values::BOUND;
use crate::domain::trees::{child, find, is_token, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{ERROR_VALUE, FlowSite, FlowSiteKind, SUCCESS_VALUE, Span, SyntaxNode};

/// The methods whose value is the success value of their receiver, or a value written in the call.
const TAKES_SUCCESS: [&str; 5] = ["unwrap", "expect", "ok", "unwrap_or", "unwrap_or_default"];
/// The methods whose value is the error value of their receiver.
const TAKES_ERROR: [&str; 3] = ["unwrap_err", "expect_err", "err"];
const METHOD_PARTS: usize = 4;
const AWAIT_PARTS: usize = 3;

/// Annotates the call sites of `node` whose value is taken as a success value: by `?`, by one of
/// [`TAKES_SUCCESS`], or by an `Ok(..)` pattern, or as an error value: by one of [`TAKES_ERROR`] or
/// by an `Err(..)` pattern; each also through `map_err` and `.await`, and those in `stored`; a
/// matched call by the pattern of each arm.
pub(super) fn mark_taken_values(node: &SyntaxNode, stored: &[(Span, &'static str)], sites: &mut [FlowSite]) {
    let mut taken = Vec::new();
    collect_taken(node, &mut taken);
    let spans: Vec<(Span, &str)> = taken.iter().map(|(value, half)| (value.span, *half)).collect();
    for site in sites.iter_mut().filter(|s| s.kind == FlowSiteKind::Call) {
        for (span, half) in spans.iter().chain(stored) {
            if *span == site.span && !site.annotations.iter().any(|a| a == half) {
                site.annotations.push((*half).to_owned());
            }
        }
    }
}

/// The expressions inside `node` of which one half is taken.
fn collect_taken<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, &'static str)>) {
    if let Some((value, half)) = taken_of(node) {
        let mut passed = Vec::new();
        chain(value, &mut passed);
        found.extend(passed.into_iter().map(|value| (value, half)));
    }
    node.children.iter().for_each(|c| collect_taken(c, found));
}

/// The calls kept in a variable of `body` whose every other mention takes the same half.
pub(super) fn stored_halves(body: &SyntaxNode) -> Vec<(Span, &'static str)> {
    let mut taken = Vec::new();
    collect_taken(body, &mut taken);
    let mut uses: HashMap<(String, &'static str), usize> = HashMap::new();
    for (used, half) in &taken {
        *uses.entry((text(used), *half)).or_default() += 1;
    }
    let mut found = Vec::new();
    collect_stored(body, body, &uses, &mut found);
    found
}

fn collect_stored(
    node: &SyntaxNode,
    body: &SyntaxNode,
    uses: &HashMap<(String, &'static str), usize>,
    found: &mut Vec<(Span, &'static str)>,
) {
    if let Some((name, value)) = binding(node) {
        for half in [SUCCESS_VALUE, ERROR_VALUE] {
            let count = uses.get(&(name.clone(), half)).copied().unwrap_or(0);
            // one mention is the declaration itself
            if count > 0 && mentions(body, &name) == count + 1 {
                let mut calls = Vec::new();
                chain(value, &mut calls);
                found.extend(calls.iter().map(|call| (call.span, half)));
            }
        }
    }
    node.children.iter().for_each(|c| collect_stored(c, body, uses, found));
}

/// The name and value of a `let` of one plain name.
fn binding(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    if node.kind != "letStatement" {
        return None;
    }
    let pattern = child(node, "patternNoTopAlt")?;
    let at = node.children.iter().position(|p| is_token(p, "'='"))?;
    Some((text(pattern), node.children.get(at + 1)?))
}

/// How often `name` is written in `node`, also as a capture of a format string.
fn mentions(node: &SyntaxNode, name: &str) -> usize {
    if !node.children.is_empty() {
        return node.children.iter().map(|c| mentions(c, name)).sum();
    }
    let written = text(node);
    let captured = written.contains(&format!("{{{name}}}")) || written.contains(&format!("{{{name}:"));
    usize::from(written == name || captured)
}

/// The expression one half of which `node` takes, and which half.
fn taken_of(node: &SyntaxNode) -> Option<(&SyntaxNode, &'static str)> {
    let parts = &node.children;
    match node.kind.as_str() {
        "expression" | "letStatement" => {}
        "matchExpression" => return matched(node),
        BOUND => return Some((parts.first()?, pattern_half(parts.get(1)?)?)),
        _ => return None,
    }
    if parts.first().is_some_and(|p| is_token(p, "'let'")) {
        let at = parts.iter().position(|p| is_token(p, "'='"))?;
        let half = parts[..at].iter().find_map(pattern_half)?;
        return Some((parts.get(at + 1)?, half));
    }
    match parts.as_slice() {
        [value, mark] if is_token(mark, "'?'") => Some((value, SUCCESS_VALUE)),
        _ => method_of(node).and_then(|(name, receiver)| Some((receiver, method_half(&name)?))),
    }
}

fn method_half(name: &str) -> Option<&'static str> {
    if TAKES_SUCCESS.contains(&name) {
        return Some(SUCCESS_VALUE);
    }
    TAKES_ERROR.contains(&name).then_some(ERROR_VALUE)
}

/// The subject of a `match` none of whose arms can bind one of its halves.
fn matched(node: &SyntaxNode) -> Option<(&SyntaxNode, &'static str)> {
    let arms = &child(node, "matchArms")?.children;
    let subject = child(node, "expression")?;
    let only = |half: &str| {
        arms.iter().filter(|a| a.kind == "matchArm").all(|arm| {
            child(arm, "pattern").is_none_or(|p| pattern_half(p) == Some(half) || find(p, "identifierPattern").is_none())
        })
    };
    [SUCCESS_VALUE, ERROR_VALUE].into_iter().find(|half| only(half)).map(|half| (subject, half))
}

/// The name and receiver of a method call.
fn method_of(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let parts = &node.children;
    let method = parts.len() >= METHOD_PARTS && is_token(&parts[1], "'.'") && parts[2].kind == "pathExprSegment";
    method.then(|| (text(&parts[2]), &parts[0]))
}

/// `value` and each expression it passes a success value on from.
fn chain<'a>(value: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    let parts = &value.children;
    let awaited = parts.len() == AWAIT_PARTS && is_token(&parts[1], "'.'") && text(&parts[2]) == "await";
    let inner = if awaited {
        parts.first()
    } else {
        method_of(value).filter(|(name, _)| name == "map_err").map(|(_, receiver)| receiver)
    };
    if let Some(inner) = inner {
        chain(inner, found);
    }
    found.push(value);
}

/// The half that a whole `Ok(..)` or `Err(..)` pattern takes.
pub(super) fn pattern_half(node: &SyntaxNode) -> Option<&'static str> {
    match node.kind.as_str() {
        "tupleStructPattern" => match node.children.first().map(text)?.as_str() {
            "Ok" | "Result::Ok" => Some(SUCCESS_VALUE),
            "Err" | "Result::Err" => Some(ERROR_VALUE),
            _ => None,
        },
        "pattern" | "patternNoTopAlt" | "patternWithoutRange" => match node.children.as_slice() {
            [only] => pattern_half(only),
            _ => None,
        },
        _ => None,
    }
}
