//! `sync-call-in-async-method`: a call, inside an `async` method, of a blocking method whose
//! `Async` counterpart exists (`Read`, `Write`, `Flush` and `CopyTo` of a `Stream` or a
//! `FileStream`, `ReadToEnd` and `ReadLine` of a `StreamReader`, `Write`, `WriteLine` and `Flush`
//! of a `StreamWriter`), `Task.Wait()` and the `Result` of a task. A `MemoryStream` is left out,
//! and so is a method that tests `IsCompleted` or awaits the tasks together first. The receiver
//! must resolve to the library type.

use super::library::{FACT_KINDS, MemberCall, as_call, core, is_type, type_of};
use super::tree::DEFERRED;
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("sync-call-in-async-method", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const TASK: &str = "System.Threading.Tasks.Task";
const STREAMS: [&str; 2] = ["System.IO.Stream", "System.IO.FileStream"];
/// Words that show the code looks at a task before it reads it, so the read does not block.
const COMPLETION: [&str; 5] = ["IsCompleted", "IsCompletedSuccessfully", "WhenAll", "WhenAny", "WaitAsync"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    methods(root, types, &mut found);
    found
}

fn methods(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let is_async = node.kind == "member_declaration" && node.children.iter().any(|c| text(c) == "async") && child(node, "member_body").is_some_and(|b| child(b, "method_declaration").is_some());
    if is_async {
        let may_read_result = !COMPLETION.iter().any(|w| text(node).contains(w));
        blocking(node, types, may_read_result, found);
        return;
    }
    node.children.iter().for_each(|c| methods(c, types, found));
}

fn blocking(node: &SyntaxNode, types: &UnitTypeFacts, may_read_result: bool, found: &mut Vec<Span>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if let Some(call) = as_call(node).filter(|c| blocking_call(c, types)) {
        found.push(call.node.span);
    } else if may_read_result && is_result(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| blocking(c, types, may_read_result, found));
}

fn blocking_call(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    let receiver = type_of(types, call.receiver);
    let on = |names: &[&str]| names.iter().any(|n| is_type(receiver, n));
    match call.name.as_str() {
        "Read" | "Write" | "Flush" | "CopyTo" if on(&STREAMS) => true,
        "ReadToEnd" | "ReadLine" => on(&["System.IO.StreamReader"]),
        "Write" | "WriteLine" => on(&["System.IO.StreamWriter"]) && matches!(call.args.as_slice(), [only] if is_type(type_of(types, only), "System.String")),
        "Flush" => on(&["System.IO.StreamWriter"]),
        "Wait" => call.args.is_empty() && is_type(receiver, TASK),
        _ => false,
    }
}

/// `task.Result`, where `task` is a `Task<T>`.
fn is_result(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [receiver, dot, name] = node.children.as_slice() else { return false };
    node.kind == "primary_expression"
        && text(dot) == "."
        && text(name) == "Result"
        && type_of(types, core(receiver)).is_some_and(|t| t.name == TASK && t.array_depth == 0 && !t.arguments.is_empty())
}
