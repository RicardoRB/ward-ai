//! The names a file registers as callbacks: a function passed as `callback=handler`, or to a call
//! that registers one (`app.add_role("gh", handler)`, `signal.connect(handler)`). The framework
//! that calls it fixes its signature. Reads the call trailers `( ... )` of the Python tree, whose
//! arguments are `NAME` tokens, wrapped in single-child nodes, or `argument` nodes.
use super::walk::text;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const NAME: &str = "NAME";
const TRAILER: &str = "trailer";
const ARGLIST: &str = "arglist";
const ARGUMENT: &str = "argument";
const CALLBACK_KEYWORD: &str = "callback";
/// Calls that register their argument as a handler of an event, a role or a signal.
const REGISTERING: [&str; 4] = ["add_role", "register_local_role", "register_canonical_role", "connect"];

/// The bare names that a call of the file hands over as a callback.
#[must_use]
pub fn callback_names(root: &SyntaxNode) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    collect(root, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut BTreeSet<String>) {
    for (at, child) in node.children.iter().enumerate() {
        if at > 0 && is_call(child) {
            let registering = callee(&node.children[at - 1]).is_some_and(|name| REGISTERING.contains(&name.as_str()));
            arguments(child).into_iter().for_each(|argument| handed_over(argument, registering, found));
        }
        collect(child, found);
    }
}

fn is_call(node: &SyntaxNode) -> bool {
    node.kind == TRAILER && node.children.first().is_some_and(|open| text(open) == "(")
}

/// The name a call goes to: the token before the `(`, or the one after a `.`.
fn callee(before: &SyntaxNode) -> Option<String> {
    match before.children.as_slice() {
        [] => (before.kind == NAME).then(|| text(before)),
        [dot, name] if before.kind == TRAILER && text(dot) == "." => Some(text(name)),
        _ => None,
    }
}

fn arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    match call.children.as_slice() {
        [_, inner, _] if inner.kind == ARGLIST => inner.children.iter().collect(),
        [_, inner, _] => vec![inner],
        _ => Vec::new(),
    }
}

/// The token under `node` when only single-child wrappers (`test`, `or_test`, ...) surround it.
fn bare(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [] => Some(node),
        [only] => bare(only),
        _ => None,
    }
}

fn handed_over(argument: &SyntaxNode, registering: bool, found: &mut BTreeSet<String>) {
    let (keyword, value) = match argument.children.as_slice() {
        [key, equals, value] if argument.kind == ARGUMENT && text(equals) == "=" => (Some(text(key)), value),
        _ => (None, argument),
    };
    let wanted = keyword.as_deref().map_or(registering, |key| key == CALLBACK_KEYWORD);
    if wanted && let Some(name) = bare(value).filter(|leaf| leaf.kind == NAME) {
        found.insert(text(name));
    }
}
