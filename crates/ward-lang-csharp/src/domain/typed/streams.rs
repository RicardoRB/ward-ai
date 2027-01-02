//! The rules on streams: the result of `Stream.Read` or `ReadAsync` dropped
//! (`stream-read-result-ignored`), and `StreamReader.EndOfStream` read in an async method
//! (`end-of-stream-in-async-method`). The receiver must be known to be one of the library types.

use super::library::{FACT_KINDS, MemberCall, as_call, core, is_type, type_of};
use super::tree::DEFERRED;
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("stream-read-result-ignored", (KINDS, &[FactKind::Type], read_ignored)),
    ("end-of-stream-in-async-method", (KINDS, &[FactKind::Type], end_of_stream_in_async)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const STREAMS: [&str; 3] = ["System.IO.Stream", "System.IO.MemoryStream", "System.IO.FileStream"];

pub(super) fn read_ignored(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    statements(root, types, &mut found);
    found
}

fn statements(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "expression_statement" && let Some(first) = node.children.first() {
        let expression = core(first);
        let awaited = if expression.kind == "await_expression" { expression.children.last().map(core) } else { Some(expression) };
        if let Some(call) = awaited.and_then(|e| through_configure_await(as_call(e)?)) {
            let read = matches!(call.name.as_str(), "Read" | "ReadAsync") && STREAMS.iter().any(|s| is_type(type_of(types, call.receiver), s));
            if read {
                found.push(call.node.span);
            }
        }
    }
    node.children.iter().for_each(|c| statements(c, types, found));
}

/// The call that `call.ConfigureAwait(...)` waits on, or the call itself.
fn through_configure_await(call: MemberCall<'_>) -> Option<MemberCall<'_>> {
    if call.name == "ConfigureAwait" { as_call(core(call.receiver)) } else { Some(call) }
}

pub(super) fn end_of_stream_in_async(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    methods(root, types, &mut found);
    found
}

fn methods(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let is_async = node.kind == "member_declaration" && node.children.iter().any(|c| text(c) == "async");
    if is_async {
        reads(node, types, found);
        return;
    }
    node.children.iter().for_each(|c| methods(c, types, found));
}

fn reads(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "primary_expression"
        && let [receiver, dot, name] = node.children.as_slice()
        && text(dot) == "."
        && text(name) == "EndOfStream"
        && is_type(type_of(types, receiver), "System.IO.StreamReader")
    {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| reads(c, types, found));
}
