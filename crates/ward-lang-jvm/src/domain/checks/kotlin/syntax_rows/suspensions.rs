//! `runCatching` in a suspend function, when its block may suspend: only then can a cancellation
//! reach it and be swallowed. Without types a call may suspend unless the file declares only
//! non-suspending functions of its name, or it is a standard function that cannot.

use super::{Options, child, has_modifier};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const POSTFIX: &str = "postfixUnaryExpression";
/// Standard functions that are not `suspend`: the inline ones among them can still run a suspending
/// lambda, whose own calls are read like any other.
const PLAIN: [&str; 52] = [
    "runCatching", "let", "run", "also", "apply", "with", "takeIf", "takeUnless", "use",
    "getOrNull", "getOrDefault", "getOrElse", "getOrThrow", "onSuccess", "onFailure",
    "toInt", "toIntOrNull", "toLong", "toLongOrNull", "toDouble", "toDoubleOrNull", "toFloat",
    "toFloatOrNull", "toBoolean", "toByte", "toShort", "toString", "toRegex",
    "trim", "trimStart", "trimEnd", "split", "lines", "substring", "substringBefore",
    "substringAfter", "removePrefix", "removeSuffix", "replace", "lowercase", "uppercase",
    "isBlank", "isEmpty", "isNotBlank", "isNotEmpty", "map", "mapNotNull", "filter", "first",
    "last", "single", "parse",
];

/// Whether a `name` called in the file is surely not `suspend`, by the functions of that name.
type Functions = BTreeMap<String, bool>;

fn plain_functions(root: &SyntaxNode) -> Functions {
    let mut found = Functions::new();
    for visit in visits(root, &|kind| kind == "functionDeclaration") {
        if let Some(name) = child(visit.node, "identifier") {
            *found.entry(text(name)).or_insert(true) &= !has_modifier(visit.node, "suspend");
        }
    }
    found
}

/// The name each call of the chain `parts` calls.
fn callees(parts: &[SyntaxNode]) -> impl Iterator<Item = String> {
    parts.windows(2).filter(|pair| child(&pair[1], "callSuffix").is_some()).map(|pair| {
        let written = if child(&pair[0], "callSuffix").is_some() { String::new() } else { text(&pair[0]) };
        written.trim_start_matches(['?', '.']).to_owned()
    })
}

/// Whether the arguments of a `runCatching` call, its block included, hold a point that may
/// suspend.
fn may_suspend(call: &SyntaxNode, functions: &Functions) -> bool {
    let plain = |name: &str| functions.get(name).copied().unwrap_or_else(|| PLAIN.contains(&name));
    // a `for` over a channel suspends with no call, and a reference may name a suspend function
    !visits(call, &|kind| kind == "forExpression" || kind == "callableReference").is_empty()
        || visits(call, &|kind| kind == POSTFIX).into_iter().any(|visit| callees(&visit.node.children).any(|name| !plain(&name)))
}

/// The arguments of the call of `runCatching`, if `node` calls it.
fn run_catching(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let at = node.children.iter().position(|part| text(part).trim_start_matches(['?', '.']) == "runCatching")?;
    node.children.get(at + 1).filter(|part| child(part, "callSuffix").is_some())
}

/// Each `runCatching` of a suspend function whose block may suspend.
#[must_use]
pub fn suspend_fun_swallowed_cancellation(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let functions = plain_functions(root);
    visits(root, &|kind| kind == POSTFIX)
        .into_iter()
        .filter(|visit| {
            let mut enclosing = visit.ancestors.iter().filter(|a| a.kind == "functionDeclaration").peekable();
            enclosing.peek().is_some() && enclosing.all(|function| has_modifier(function, "suspend"))
        })
        .filter(|visit| run_catching(visit.node).is_some_and(|call| may_suspend(call, &functions)))
        // without types the block is not proven to suspend
        .map(|visit| RuleMatch::at(visit.node.span, options.say("")).with_certainty(Certainty::Low))
        .collect()
}
