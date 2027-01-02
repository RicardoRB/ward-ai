//! `insecure-xml-processing`: a class that derives straight from `XmlDocument` or `XmlTextReader`
//! and has no instance constructor, or has one that neither sets `XmlResolver` to `null` or to an
//! `XmlSecureResolver` nor (for the reader) prohibits DTD processing. A partial class, a class with
//! a primary constructor, a constructor that chains to `this(...)` and a constructor that calls one
//! of its own methods are left alone: the setting may be made elsewhere.

use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("insecure-xml-processing", (&["class_declaration"], &[FactKind::Members], find)),
];

const DOCUMENT: &str = "System.Xml.XmlDocument";
const READER: &str = "System.Xml.XmlTextReader";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "class_declaration" && !d.mods.contains("partial") && child(d.node, "primary_parameters").is_none()) {
        let base = types.members_of(&decl.node.span).and_then(|m| m.base_class.as_ref()).map(|b| b.name.as_str());
        if let Some(base) = base.filter(|b| *b == DOCUMENT || *b == READER) {
            report(decl, base == READER, &mut found);
        }
    }
    found
}

fn report(decl: &TypeDecl<'_>, is_reader: bool, found: &mut Vec<Span>) {
    let constructors: Vec<&Member<'_>> = decl.members.iter().filter(|m| m.body.kind == "constructor_declaration" && !m.mods.contains("static")).collect();
    if constructors.is_empty() {
        found.push(child(decl.node, "identifier").map_or(decl.node.span, |name| name.span));
    }
    found.extend(constructors.iter().filter(|c| !chains_to_this(c.body) && !secures(c.body, is_reader) && !calls_own_method(c.body)).map(|c| c.body.span));
}

fn chains_to_this(constructor: &SyntaxNode) -> bool {
    child(constructor, "constructor_initializer").is_some_and(|init| init.children.iter().any(|c| text(c) == "this"))
}

fn secures(node: &SyntaxNode, is_reader: bool) -> bool {
    if node.kind == "expression" && sets_secure_value(node, is_reader) {
        return true;
    }
    node.children.iter().any(|c| secures(c, is_reader))
}

/// `XmlResolver = null`, `XmlResolver = new XmlSecureResolver(...)` and, for the reader, a
/// prohibited DTD, written on the object itself.
fn sets_secure_value(assignment: &SyntaxNode, is_reader: bool) -> bool {
    let [left, operator, right] = assignment.children.as_slice() else { return false };
    if operator.kind != "assignment_operator" || text(operator) != "=" {
        return false;
    }
    let target = text(left);
    let target = target.strip_prefix("this.").or_else(|| target.strip_prefix("base.")).unwrap_or(&target);
    let value = text(right);
    match target {
        "XmlResolver" => value == "null" || value.starts_with("newXmlSecureResolver("),
        "DtdProcessing" => is_reader && value.ends_with("DtdProcessing.Prohibit"),
        "ProhibitDtd" => is_reader && value == "true",
        _ => false,
    }
}

/// A call `Name(...)` on the object itself, which may make the setting.
fn calls_own_method(node: &SyntaxNode) -> bool {
    let own = node.kind == "primary_expression" && matches!(node.children.as_slice(), [callee, open, ..] if callee.kind == "primary_expression" && callee.children.first().is_some_and(|c| c.kind == "simple_name") && text(open) == "(");
    own || node.children.iter().any(calls_own_method)
}
