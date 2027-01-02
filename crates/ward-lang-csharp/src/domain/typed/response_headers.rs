//! `max-response-headers-length`: `HttpClientHandler.MaxResponseHeadersLength` set to a constant
//! above 128. The property counts kilobytes, so a large number is most likely a byte count. The
//! handler must resolve to `HttpClientHandler`, through the receiver of an assignment or the
//! type an object initializer creates.

use super::library::{core, is_type, type_of};
use crate::domain::syntax::{is_assignment, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{ConstantValue, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("max-response-headers-length", (KINDS, &[FactKind::Type, FactKind::Constant], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "argument_value", "literal", "simple_name", "type_"];
const HANDLER: &str = "System.Net.Http.HttpClientHandler";
const PROPERTY: &str = "MaxResponseHeadersLength";
const LARGEST: i64 = 128;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, None, &mut found);
    found
}

/// `initialized` tells that `node` sits in the initializer of a handler being created.
fn visit(node: &SyntaxNode, types: &UnitTypeFacts, initialized: Option<bool>, found: &mut Vec<Span>) {
    let inside = created_type(node).map_or(initialized, |ty| Some(is_type(types.type_of(&ty.span), HANDLER)));
    if is_assignment(node) && text(&node.children[1]) == "=" && sets_property(&node.children[0], types, inside == Some(true)) && too_large(&node.children[2], types) {
        found.push(node.span);
    }
    let next = if is_assignment(node) { None } else { inside };
    node.children.iter().for_each(|c| visit(c, types, next, found));
}

/// The type written in a `new Type { ... }` or `new Type(...)` node, which the grammar reads as an array creation.
fn created_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let [new, ty, ..] = node.children.as_slice() else { return None };
    (node.kind == "array_creation_expression" && text(new) == "new" && ty.kind == "type_").then_some(ty)
}

/// Whether `target` is the property of a handler: `handler.Property`, or the bare name in an initializer.
fn sets_property(target: &SyntaxNode, types: &UnitTypeFacts, in_initializer: bool) -> bool {
    let target = core(target);
    match target.children.as_slice() {
        [receiver, dot, name] => text(dot) == "." && text(name) == PROPERTY && is_type(type_of(types, core(receiver)), HANDLER),
        _ => in_initializer && text(target) == PROPERTY,
    }
}

fn too_large(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    matches!(types.constant(&core(value).span), Some(ConstantValue::Long(n)) if *n > LARGEST)
}
