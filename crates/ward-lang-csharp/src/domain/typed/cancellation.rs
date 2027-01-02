//! `cancellation-token-not-forwarded`: a method whose last parameter is the only
//! `CancellationToken` calls a library method that has an overload with a token and passes none.
//! The calls the rule knows are `Task.Delay` over one value and `FlushAsync()` of a stream,
//! both resolved from the library table. A call inside a lambda or a local function is left out:
//! it may run after the method, with another token.

use super::library::{FACT_KINDS, MemberCall, as_call, call_of, type_of};
use super::tree::DEFERRED;
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("cancellation-token-not-forwarded", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const DELAY_VALUES: [&str; 2] = ["System.Int32", "System.TimeSpan"];
const STREAMS: [&str; 3] = ["System.IO.Stream", "System.IO.MemoryStream", "System.IO.FileStream"];
const TOKEN_TYPES: [&str; 2] = ["CancellationToken", "System.Threading.CancellationToken"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    methods(root, types, &mut found);
    found
}

fn methods(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "method_declaration" && ends_with_only_token(node) {
        calls_without_token(node, types, found);
    }
    node.children.iter().for_each(|c| methods(c, types, found));
}

/// Whether the last parameter of the method is a `CancellationToken` and no other is.
fn ends_with_only_token(method: &SyntaxNode) -> bool {
    let Some(list) = child(method, "parameter_list") else { return false };
    let is_token = |p: &SyntaxNode| child(p, "type_").is_some_and(|t| TOKEN_TYPES.contains(&text(t).as_str()));
    let parameters: Vec<&SyntaxNode> = children(list, "parameter").collect();
    parameters.last().is_some_and(|p| is_token(p)) && parameters.iter().filter(|p| is_token(p)).count() == 1
}

fn calls_without_token(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    for c in &node.children {
        if DEFERRED.contains(&c.kind.as_str()) {
            continue;
        }
        if as_call(c).is_some_and(|call| lacks_token(&call, types)) {
            found.push(c.span);
        }
        calls_without_token(c, types, found);
    }
}

fn lacks_token(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    match call.name.as_str() {
        "Delay" => call.args.len() == 1 && matches!(text(call.receiver).as_str(), "Task" | "System.Threading.Tasks.Task") && delay_value(call.args[0], types),
        "FlushAsync" => call.args.is_empty() && STREAMS.iter().any(|s| call_of(types, call.node, s).is_some_and(|t| t.name == "FlushAsync" && t.parameters.is_empty())),
        _ => false,
    }
}

/// Whether the argument is a known number of milliseconds or a `TimeSpan`: the overloads with a token take those.
fn delay_value(arg: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    type_of(types, arg).is_some_and(|t| t.array_depth == 0 && DELAY_VALUES.contains(&t.name.as_str()))
}
