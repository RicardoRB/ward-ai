//! `xml-schema-added-by-url`: a call `set.Add(namespace, address)` on an `XmlSchemaSet`, whose
//! second argument is a `string`: that overload downloads the schema from the address. The
//! receiver and the argument must both have a known type; the other overloads take a reader or a
//! schema.

use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("xml-schema-added-by-url", (&["primary_expression", "argument_value"], &[FactKind::Type], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "primary_expression" && adds_by_url(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn adds_by_url(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let [callee, open, list, close] = call.children.as_slice() else { return false };
    let [receiver, dot, name] = callee.children.as_slice() else { return false };
    if text(open) != "(" || text(close) != ")" || list.kind != "argument_list" || text(dot) != "." || text(name) != "Add" {
        return false;
    }
    let arguments: Vec<&SyntaxNode> = children(list, "argument").collect();
    let [_, location] = arguments.as_slice() else { return false };
    types.type_of(&receiver.span).is_some_and(|t| t.name == "System.Xml.Schema.XmlSchemaSet" && t.array_depth == 0)
        && child(location, "argument_value").and_then(|value| types.type_of(&value.span)).is_some_and(is_string)
}

fn is_string(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && matches!(ty.name.as_str(), "string" | "System.String")
}
