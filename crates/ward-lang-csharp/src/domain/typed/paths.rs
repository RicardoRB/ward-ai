//! `path-combine-overload-preferred`: `Path.Combine(Path.Combine(a, b), c)`, which allocates a
//! string for each call where one call with all the segments gives the same path. `Path.Join`
//! has the overloads that take more segments from .NET 5 on, so it is reported only where every
//! target has them. A call split through a local is not followed.

use super::framework::targets_net;
use super::library::{FACT_KINDS, MemberCall, as_call, call_of, core};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("path-combine-overload-preferred", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const PATH: &str = "System.IO.Path";
/// The first release of .NET with `Path.Join` over three and four strings.
const JOIN_FROM: u32 = 5;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some(call) = as_call(node).filter(|c| nests_itself(c, types)) {
        found.push(call.node.span);
        return;
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// Whether the call is a `Path.Combine` or `Path.Join` that has the same method among its arguments.
fn nests_itself(call: &MemberCall<'_>, types: &UnitTypeFacts) -> bool {
    let known = match call.name.as_str() {
        "Combine" => true,
        "Join" => targets_net(types, JOIN_FROM),
        _ => false,
    };
    known && is_path_call(call.node, &call.name, types) && call.args.iter().any(|a| as_call(core(a)).is_some_and(|inner| inner.name == call.name && is_path_call(inner.node, &call.name, types)))
}

fn is_path_call(node: &SyntaxNode, name: &str, types: &UnitTypeFacts) -> bool {
    call_of(types, node, PATH).is_some_and(|t| t.name == name && t.parameters.iter().all(|p| p.name == "System.String"))
}
