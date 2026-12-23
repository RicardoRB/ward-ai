//! Which calls have their value taken as the success value of a `Result`, so that the taint of an
//! `Err(..)` stays out of an `Ok` value (#1370).

use super::values::BOUND;
use crate::domain::trees::{child, find, is_token, text};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, SUCCESS_VALUE, Span, SyntaxNode};

/// The methods whose value is the success value of their receiver, or a value written in the call.
const TAKES_SUCCESS: [&str; 5] = ["unwrap", "expect", "ok", "unwrap_or", "unwrap_or_default"];
const METHOD_PARTS: usize = 4;
const AWAIT_PARTS: usize = 3;

/// Annotates the call sites of `node` whose value is taken as a success value: by `?`, by one of
/// [`TAKES_SUCCESS`], or by an `Ok(..)` pattern of `let`, each also through `map_err` and `.await`,
/// and those in `stored`; a matched call by the pattern of each arm.
pub(super) fn mark_success_values(node: &SyntaxNode, stored: &[Span], sites: &mut [FlowSite]) {
    let mut taken = Vec::new();
    collect_taken(node, &mut taken);
    let spans: Vec<Span> = taken.iter().map(|value| value.span).collect();
    for site in sites.iter_mut().filter(|s| s.kind == FlowSiteKind::Call) {
        if spans.contains(&site.span) || stored.contains(&site.span) {
            site.annotations.push(SUCCESS_VALUE.to_owned());
        }
    }
}

/// The expressions inside `node` whose success value is taken.
fn collect_taken<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if let Some(value) = taken_of(node) {
        chain(value, found);
    }
    node.children.iter().for_each(|c| collect_taken(c, found));
}

/// The calls kept in a variable of `body` whose every other mention takes its success value.
pub(super) fn stored_successes(body: &SyntaxNode) -> Vec<Span> {
    let mut taken = Vec::new();
    collect_taken(body, &mut taken);
    let mut found = Vec::new();
    collect_stored(body, body, &taken, &mut found);
    found
}

fn collect_stored(node: &SyntaxNode, body: &SyntaxNode, taken: &[&SyntaxNode], found: &mut Vec<Span>) {
    if let Some((name, value)) = binding(node) {
        let uses = taken.iter().filter(|used| text(used) == name).count();
        // one mention is the declaration itself
        if uses > 0 && mentions(body, &name) == uses + 1 {
            let mut calls = Vec::new();
            chain(value, &mut calls);
            found.extend(calls.iter().map(|call| call.span));
        }
    }
    node.children.iter().for_each(|c| collect_stored(c, body, taken, found));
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

/// The expression whose success value `node` takes.
fn taken_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = &node.children;
    match node.kind.as_str() {
        "expression" | "letStatement" => {}
        "matchExpression" => return success_subject(node),
        BOUND => return parts.get(1).filter(|pattern| is_ok_pattern(pattern)).and(parts.first()),
        _ => return None,
    }
    if parts.first().is_some_and(|p| is_token(p, "'let'")) {
        let at = parts.iter().position(|p| is_token(p, "'='"))?;
        return parts[..at].iter().any(is_ok_pattern).then(|| parts.get(at + 1)).flatten();
    }
    match parts.as_slice() {
        [value, mark] if is_token(mark, "'?'") => Some(value),
        _ => method_of(node).filter(|(name, _)| TAKES_SUCCESS.contains(&name.as_str())).map(|(_, receiver)| receiver),
    }
}

/// The subject of a `match` none of whose arms can bind the error value of it.
fn success_subject(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let arms = &child(node, "matchArms")?.children;
    let safe = |arm: &SyntaxNode| child(arm, "pattern").is_none_or(|p| is_ok_pattern(p) || find(p, "identifierPattern").is_none());
    let subject = child(node, "expression")?;
    arms.iter().filter(|a| a.kind == "matchArm").all(safe).then_some(subject)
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

/// Whether the whole pattern is `Ok(..)`.
fn is_ok_pattern(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "tupleStructPattern" => node.children.first().is_some_and(|path| matches!(text(path).as_str(), "Ok" | "Result::Ok")),
        "pattern" | "patternNoTopAlt" | "patternWithoutRange" => {
            matches!(node.children.as_slice(), [only] if is_ok_pattern(only))
        }
        _ => false,
    }
}
