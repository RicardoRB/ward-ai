//! `non-generic-event-handler-delegate`: a visible, non-generic delegate that returns `void` and
//! takes an `object` and a type derived from `EventArgs`, the shape `EventHandler<TEventArgs>`
//! already covers. The second parameter must resolve to `EventArgs` or a type that has it as an
//! ancestor.

use super::tree::{has_ancestor, type_declarations};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("non-generic-event-handler-delegate", (KINDS, &[FactKind::Members, FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["delegate_declaration", "type_"];
const EVENT_ARGS: &str = "System.EventArgs";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .into_iter()
        .filter(|d| d.node.kind == "delegate_declaration" && d.externally_visible && is_handler(d.node, types))
        .map(|d| d.name_span())
        .collect()
}

fn is_handler(delegate: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let void = child(delegate, "return_type").is_some_and(|r| text(r) == "void");
    let generic = child(delegate, "type_parameter_list").is_some();
    let Some(list) = child(delegate, "parameter_list") else { return false };
    let parameters: Vec<&SyntaxNode> = children(list, "parameter").collect();
    let [first, second] = parameters.as_slice() else { return false };
    let plain = |p: &SyntaxNode| p.children.len() == 2 && child(p, "type_").is_some();
    void && !generic && plain(first) && plain(second) && child(first, "type_").is_some_and(|t| text(t) == "object") && child(second, "type_").is_some_and(|t| event_args(t, types))
}

fn event_args(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.type_of(&node.span).is_some_and(|t| t.name == EVENT_ARGS && t.array_depth == 0) || types.members_of(&node.span).is_some_and(|m| has_ancestor(m, EVENT_ARGS))
}
