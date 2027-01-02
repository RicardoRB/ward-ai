//! `xml-parsed-without-xml-reader`: XML handed to the library as a stream, a text reader or a
//! path, so that the library builds the reader and the caller cannot set what it does with a
//! document type definition. The calls are `DataSet.ReadXml`, `DataSet.ReadXmlSchema`
//! and `XmlSerializer.Deserialize`, on a receiver of that exact type, and
//! `new XPathDocument(...)`, each with a first argument of a known type that is such a source.

use super::library::{as_call, type_of};
use crate::domain::syntax::{child, children};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("xml-parsed-without-xml-reader", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "object_creation_expression", "argument_value", "simple_name"];

/// The receivers, by their type, and the methods of that type that read XML.
const READERS: [(&str, &[&str]); 2] = [
    ("System.Data.DataSet", &["ReadXml", "ReadXmlSchema"]),
    ("System.Xml.Serialization.XmlSerializer", &["Deserialize"]),
];

/// The types of a source that is not an `XmlReader`.
const SOURCES: [&str; 8] = [
    "string",
    "System.String",
    "System.IO.Stream",
    "System.IO.FileStream",
    "System.IO.MemoryStream",
    "System.IO.TextReader",
    "System.IO.StreamReader",
    "System.IO.StringReader",
];

const XPATH_DOCUMENT: &str = "System.Xml.XPath.XPathDocument";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if reads_without_reader(node, types) || creates_from_source(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn is_source(ty: &TypeRef) -> bool {
    ty.array_depth == 0 && SOURCES.contains(&ty.name.as_str())
}

/// The first argument has a type that is a source and so no `XmlReader`, which the overloads of
/// these methods settle without a resolved call: no source type derives from `XmlReader`.
fn reads_without_reader(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(call) = as_call(node) else { return false };
    let Some(owner) = type_of(types, call.receiver).filter(|t| t.array_depth == 0) else { return false };
    let listed = READERS.iter().any(|(declaring, names)| *declaring == owner.name && names.contains(&call.name.as_str()));
    listed && call.args.first().and_then(|value| type_of(types, value)).is_some_and(is_source)
}

fn creates_from_source(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    if node.kind != "object_creation_expression" || !super::library::is_type(type_of(types, node), XPATH_DOCUMENT) {
        return false;
    }
    let first = child(node, "argument_list").and_then(|list| children(list, "argument").next());
    first.and_then(|argument| child(argument, "argument_value")).and_then(|value| type_of(types, value)).is_some_and(is_source)
}
