//! `task-delay-not-cancelled-after-when-any`: `Task.WhenAny` given a `Task.Delay` that has no
//! cancellation token, directly or through a local that starts as one and is never assigned again.
//! A delay without a token keeps its timer running after another task wins the race and nothing
//! can cancel it. The delay must be the overload over a number of milliseconds or a `TimeSpan`.

use super::body_locals::{methods, scopes_of, variables};
use super::library::{FACT_KINDS, as_call, core, member_calls, type_of};
use crate::domain::syntax::text;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("task-delay-not-cancelled-after-when-any", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const VALUES: [&str; 2] = ["System.Int32", "System.TimeSpan"];

fn is_task(receiver: &SyntaxNode) -> bool {
    matches!(text(receiver).as_str(), "Task" | "System.Threading.Tasks.Task")
}

/// Whether `node` is `Task.Delay(value)` with no token.
fn tokenless_delay(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    as_call(node).is_some_and(|c| c.name == "Delay" && is_task(c.receiver) && c.args.len() == 1 && type_of(types, c.args[0]).is_some_and(|t| t.array_depth == 0 && VALUES.contains(&t.name.as_str())))
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found = Vec::new();
    for method in methods(root) {
        let held: HashSet<usize> = variables(method, &scopes)
            .iter()
            .filter(|v| !v.writes() && v.init.is_some_and(|i| tokenless_delay(i, types)))
            .flat_map(|v| v.uses.iter().map(|u| u.ident.span.start_offset()))
            .collect();
        let races = member_calls(method).into_iter().filter(|c| c.name == "WhenAny" && is_task(c.receiver));
        found.extend(races.filter(|c| c.args.iter().any(|a| waits_on_delay(a, &held, types))).map(|c| c.node.span));
    }
    found
}

fn waits_on_delay(arg: &SyntaxNode, held: &HashSet<usize>, types: &UnitTypeFacts) -> bool {
    let value = core(arg);
    tokenless_delay(value, types) || (value.kind == "simple_name" && value.children.first().is_some_and(|i| held.contains(&i.span.start_offset())))
}
