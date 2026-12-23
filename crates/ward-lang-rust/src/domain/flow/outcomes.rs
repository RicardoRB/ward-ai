//! Which calls have their value taken as only one half of a `Result`, its success value or its
//! error value, so that the taint of the other half stays out (#1370, #1372).

use super::results::{Variables, method_call, unwrapped};
use super::values::{BOUND, JOINED};
use crate::domain::trees::{child, find, is_token, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{ERROR_VALUE, FlowSite, FlowSiteKind, SUCCESS_VALUE, Span, SyntaxNode};

/// The methods whose value is the success value of their receiver, or a value written in the call.
const TAKES_SUCCESS: [&str; 5] = ["unwrap", "expect", "ok", "unwrap_or", "unwrap_or_default"];
/// The methods whose value is the error value of their receiver.
const TAKES_ERROR: [&str; 3] = ["unwrap_err", "expect_err", "err"];
const ASKS: [&str; 4] = ["is_ok", "is_err", "is_some", "is_none"];

/// Annotates the call sites of `node` whose value is taken as a success value: by `?`, by one of
/// [`TAKES_SUCCESS`], or by an `Ok(..)` pattern, or as an error value: by one of [`TAKES_ERROR`] or
/// by an `Err(..)` pattern; each also through `map_err` and `.await`, and those in `stored`; a
/// matched call by the pattern of each arm.
pub(super) fn mark_taken_values(node: &SyntaxNode, stored: &[(Span, &'static str)], sites: &mut [FlowSite]) {
    let variables = Variables::default();
    let mut taken = Vec::new();
    collect_taken(node, &variables, &mut taken);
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
fn collect_taken<'a>(node: &'a SyntaxNode, variables: &'a Variables, found: &mut Vec<(&'a SyntaxNode, &'static str)>) {
    match node.children.as_slice() {
        [value, _] if node.kind == BOUND && value.kind == JOINED => {
            for source in &value.children {
                let half = if source.kind == SUCCESS_VALUE { SUCCESS_VALUE } else { ERROR_VALUE };
                source.children.iter().for_each(|inner| passed(inner, half, variables, found));
            }
        }
        _ => {
            if let Some((value, half)) = taken_of(node) {
                passed(value, half, variables, found);
            }
            found.extend(variables.passed_over(node).iter().map(|source| (source.node, source.half)));
        }
    }
    node.children.iter().for_each(|c| collect_taken(c, variables, found));
}

/// `value` and each expression that its `half` comes from.
fn passed<'a>(
    value: &'a SyntaxNode,
    half: &'static str,
    variables: &'a Variables,
    found: &mut Vec<(&'a SyntaxNode, &'static str)>,
) {
    found.push((value, half));
    found.extend(variables.sources(value, half).iter().map(|source| (source.node, source.half)));
}

/// How often each half of each expression is taken inside `node`.
fn collect_uses(node: &SyntaxNode, uses: &mut HashMap<(String, &'static str), usize>) {
    if let Some((value, half)) = taken_of(node) {
        let variables = Variables::default();
        let mut taken = Vec::new();
        passed(value, half, &variables, &mut taken);
        let mut named: Vec<(String, &'static str)> =
            taken.iter().map(|(value, half)| (text(unwrapped(value)), *half)).collect();
        named.sort_unstable();
        named.dedup();
        named.into_iter().for_each(|used| *uses.entry(used).or_default() += 1);
    }
    node.children.iter().for_each(|c| collect_uses(c, uses));
}

/// The calls kept in a variable of `body` whose every other mention takes the same half.
pub(super) fn stored_halves(body: &SyntaxNode) -> Vec<(Span, &'static str)> {
    let mut uses: HashMap<(String, &'static str), usize> = HashMap::new();
    collect_uses(body, &mut uses);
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
                let variables = Variables::default();
                let mut calls = Vec::new();
                passed(value, half, &variables, &mut calls);
                found.extend(calls.iter().map(|(call, half)| (call.span, *half)));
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

/// How often `name` is written in `node`, also as a capture of a format string; a question about
/// its variant takes neither half.
pub(super) fn mentions(node: &SyntaxNode, name: &str) -> usize {
    let asks = method_call(node).is_some_and(|(method, receiver, _)| ASKS.contains(&method.as_str()) && text(receiver) == name);
    if asks {
        return 0;
    }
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
        _ => method_call(node).and_then(|(name, receiver, _)| Some((receiver, method_half(&name)?))),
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
