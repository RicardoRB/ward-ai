//! `dataset-read-xml-in-generated-class`: a `ReadXml` call on a `DataSet` or a `DataTable` inside
//! the method `ReadXmlSerializable` of generated code, which is how a typed data set reads itself
//! back. Code counts as generated when the method is marked `DebuggerNonUserCode` and its type
//! (or a type around it) is marked `DesignerCategory`. The receiver must be of exactly the
//! library type; a call outside such a method is the business of the rule on untrusted input.

use super::library::{is_type, member_calls, type_of};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("dataset-read-xml-in-generated-class", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name"];
const DATA_TYPES: [&str; 2] = ["System.Data.DataSet", "System.Data.DataTable"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, false, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, designed: bool, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let designed = designed || (matches!(node.kind.as_str(), "type_declaration" | "member_declaration") && marked(node, "DesignerCategory"));
    if designed && node.kind == "member_declaration" && marked(node, "DebuggerNonUserCode") {
        found.extend(read_calls(node, types));
    }
    node.children.iter().for_each(|c| visit(c, designed, types, found));
}

/// The `ReadXml` calls on a data set or table in the body of `ReadXmlSerializable`, when `member` is that method.
fn read_calls(member: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let Some(method) = child(member, "member_body").and_then(|body| child(body, "method_declaration")) else { return Vec::new() };
    let named = child(method, "member_name").is_some_and(|name| text(name) == "ReadXmlSerializable");
    if !named {
        return Vec::new();
    }
    let reads = |call: &super::library::MemberCall<'_>| call.name == "ReadXml" && DATA_TYPES.iter().any(|ty| is_type(type_of(types, call.receiver), ty));
    member_calls(method).into_iter().filter(reads).map(|call| call.node.span).collect()
}

/// Whether the declaration carries the attribute `name`, in or out of its namespace and with or without the suffix.
fn marked(declaration: &SyntaxNode, name: &str) -> bool {
    children(declaration, "attributes")
        .flat_map(|attributes| children(attributes, "attribute_section"))
        .flat_map(|section| child(section, "attribute_list").into_iter().flat_map(|list| children(list, "attribute")))
        .filter_map(|attribute| child(attribute, "attribute_name").map(text))
        .any(|written| {
            let last = written.rsplit('.').next().unwrap_or_default();
            last == name || last.strip_suffix("Attribute") == Some(name)
        })
}
