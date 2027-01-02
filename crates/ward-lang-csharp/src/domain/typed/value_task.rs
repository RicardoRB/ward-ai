//! `value-task-misuse`: a `ValueTask` used in a way its contract does not allow. It is consumed
//! once, by awaiting it directly. A call that returns one and is dropped as a statement, a `.Result`
//! or `.GetAwaiter().GetResult()` read straight from such a call, and a local holding one that a
//! run of the method awaits twice are reported. The call must resolve to a method that returns
//! `ValueTask` or `ValueTask<T>`. A local used in any other way than `await` is left alone.

use super::body_locals::{Owner, Role, block_of, methods, scopes_of, variables};
use super::body_paths::most_events;
use super::library::{FACT_KINDS, as_call, core, member_calls, sole_expression};
use crate::domain::syntax::{name, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("value-task-misuse", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const VALUE_TASK: &str = "System.Threading.Tasks.ValueTask";

/// Whether `node` is a call that returns a `ValueTask`.
fn returns_value_task(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&node.span).and_then(|t| t.return_type.as_ref()).is_some_and(|r| r.array_depth == 0 && r.name == VALUE_TASK)
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    dropped(root, types, &mut found);
    found.extend(read_at_once(root, types));
    found.extend(awaited_twice(root, types));
    found
}

fn dropped(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "expression_statement"
        && let Some(call) = sole_expression(node).filter(|c| returns_value_task(c, types))
    {
        found.push(call.span);
    }
    node.children.iter().for_each(|c| dropped(c, types, found));
}

/// `Call().Result` and `Call().GetAwaiter().GetResult()` on a call that returns a `ValueTask`.
fn read_at_once(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    collect_results(root, types, &mut found);
    found.extend(member_calls(root).into_iter().filter(|c| c.name == "GetResult" && c.args.is_empty()).filter(|c| as_call(core(c.receiver)).is_some_and(|awaiter| awaiter.name == "GetAwaiter" && returns_value_task(core(awaiter.receiver), types))).map(|c| c.node.span));
    found
}

fn collect_results(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let [receiver, dot, member] = node.children.as_slice()
        && node.kind == "primary_expression"
        && text(dot) == "."
        && member.kind == "identifier"
        && text(member) == "Result"
        && returns_value_task(core(receiver), types)
    {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| collect_results(c, types, found));
}

/// A local that starts as a `ValueTask` call and is only awaited, and that one run awaits twice.
fn awaited_twice(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found = Vec::new();
    for method in methods(root) {
        let Some(block) = block_of(method) else { continue };
        for variable in variables(method, &scopes).iter().filter(|v| v.owner == Owner::Local) {
            let Some(init) = variable.init.filter(|i| returns_value_task(i, types)) else { continue };
            if !variable.uses.iter().all(|u| u.role == Role::Await && !u.captured) {
                continue;
            }
            let awaited: HashSet<usize> = variable.uses.iter().map(|u| u.ident.span.start_offset()).collect();
            let along = |n: &SyntaxNode| u32::from(n.kind == "simple_name" && name(n).is_some_and(|i| awaited.contains(&i.span.start_offset())));
            if most_events(block, &along) >= 2 {
                found.push(init.span);
            }
        }
    }
    found
}
