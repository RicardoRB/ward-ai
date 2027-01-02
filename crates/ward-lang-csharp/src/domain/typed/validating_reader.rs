//! `xml-validating-reader-without-xml-reader`: XML handed
//! to the library as a stream, a text reader or a string, so that the library builds the reader
//! and the caller cannot turn off the document type definition. The creation is
//! `new XmlValidatingReader(...)`, and its first argument must have a known type that is such a source.

use super::library::{is_type, type_of};
use crate::domain::syntax::{child, children};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("xml-validating-reader-without-xml-reader", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["object_creation_expression", "argument_value"];

const SOURCES: [&str; 6] = ["string", "System.String", "System.IO.Stream", "System.IO.FileStream", "System.IO.MemoryStream", "System.IO.TextReader"];

fn is_source(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && SOURCES.contains(&ty.name.as_str())
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found, &|n| node_is_validating_reader(n, types));
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>, hit: &dyn Fn(&SyntaxNode) -> bool) {
    if hit(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, found, hit));
}

fn node_is_validating_reader(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if node.kind != "object_creation_expression" || !is_type(type_of(types, node), "System.Xml.XmlValidatingReader") {
        return false;
    }
    let first = child(node, "argument_list").and_then(|list| children(list, "argument").next());
    first.and_then(|argument| child(argument, "argument_value")).and_then(|value| type_of(types, value)).is_some_and(is_source)
}
