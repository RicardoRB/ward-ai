//! `xml-schema-read-without-xml-reader`: `XmlSchema.Read(source, handler)` where the source is a
//! `Stream` or a `TextReader` (or a type derived from one that the table names). The library then
//! builds its own reader, so the call cannot prohibit document type definitions; the overload that
//! takes an `XmlReader` can. The overloads of the library are told apart by the type of the first
//! argument, which must be known, and the handler must be a `ValidationEventHandler` or `null`, so
//! a method of another `XmlSchema` is not mistaken for it.

use super::library::{as_call, core, type_of};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("xml-schema-read-without-xml-reader", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "argument_value", "simple_name"];
const SOURCES: [&str; 6] = ["System.IO.Stream", "System.IO.FileStream", "System.IO.MemoryStream", "System.IO.TextReader", "System.IO.StreamReader", "System.IO.StringReader"];
const HANDLER: &str = "System.Xml.Schema.ValidationEventHandler";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if reads_from_source(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn reads_from_source(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(call) = as_call(node).filter(|c| c.name == "Read" && matches!(text(c.receiver).as_str(), "XmlSchema" | "System.Xml.Schema.XmlSchema")) else { return false };
    let [source, handler] = call.args.as_slice() else { return false };
    let source_known = type_of(types, source).is_some_and(|t| t.array_depth == 0 && SOURCES.contains(&t.name.as_str()));
    let handler_known = text(core(handler)) == "null" || type_of(types, handler).is_some_and(|t| t.name == HANDLER);
    source_known && handler_known
}
