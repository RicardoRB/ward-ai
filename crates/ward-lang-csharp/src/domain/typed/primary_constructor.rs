//! `primary-constructor-preferred`: a class or struct with one public constructor that does
//! nothing but copy its parameters into the fields and automatic properties the type declares
//! (`x = p;` or `this.x = p;`), and that calls no other constructor of the type. The parameters of
//! a primary constructor say the same with less code. The constructor is reported.
//!
//! A primary constructor of a class or struct came with C# 12, so a project that compiles with an
//! older or an unknown version reports nothing. It is public, so a constructor that is private (no
//! modifier), internal or protected would get a wider access. A static member, or a property with
//! an accessor of its own, cannot be given the parameter in its initializer.

use super::project::{CSHARP_12, built_lang_major};
use super::tree::{TypeDecl, type_declarations};
use crate::domain::modern::{statement, statements_of};
use crate::domain::syntax::{child, children, is_assignment, name_text, sole_descendant, text, tokens};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("primary-constructor-preferred", (&[], &[FactKind::Type], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if built_lang_major(types) < Some(CSHARP_12) {
        return Vec::new();
    }
    type_declarations(root)
        .iter()
        .filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !d.mods.contains("partial"))
        .filter_map(copying_constructor)
        .collect()
}

/// The name of the type's only constructor when it only copies its parameters.
fn copying_constructor(decl: &TypeDecl<'_>) -> Option<Span> {
    let mut constructors = decl.members.iter().filter(|m| m.body.kind == "constructor_declaration");
    let only = constructors.next().filter(|_| constructors.next().is_none())?;
    if only.attributed || !only.mods.contains("public") || child(decl.node, "parameter_list").is_some() {
        return None;
    }
    let constructor = only.body;
    let parameters: Vec<String> = child(constructor, "parameter_list").into_iter().flat_map(|l| children(l, "parameter")).filter_map(|p| child(p, "identifier")).map(text).collect();
    let chained = child(constructor, "constructor_initializer").is_some_and(|i| tokens(i).get(1).is_none_or(|t| t != "base"));
    let body = child(constructor, "method_body").and_then(|b| child(b, "block"))?;
    let copies = statements_of(body);
    let declared = declared_names(decl);
    let all_copy = !copies.is_empty() && copies.iter().all(|s| copies_parameter(s, &parameters, &declared));
    (!parameters.is_empty() && !chained && all_copy).then(|| child(constructor, "identifier").map_or(constructor.span, |n| n.span))
}

/// The names of the fields and automatic properties of an instance, which an initializer can set.
fn declared_names(decl: &TypeDecl<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for member in decl.members.iter().filter(|m| !m.mods.contains("static") && !m.mods.contains("const")) {
        match member.body.kind.as_str() {
            "property_declaration" if is_automatic(member.body) => names.extend(child(member.body, "member_name").map(name_text)),
            "field_declaration" => {
                let declarators = child(member.body, "variable_declarators").into_iter().flat_map(|l| children(l, "variable_declarator"));
                names.extend(declarators.filter_map(|d| child(d, "identifier")).map(text));
            }
            _ => {}
        }
    }
    names
}

/// Whether every accessor of the property is a bare `get;`, `set;` or `init;`.
fn is_automatic(property: &SyntaxNode) -> bool {
    let accessors: Vec<&SyntaxNode> = child(property, "property_body").into_iter().flat_map(|body| children(body, "accessor_declaration")).collect();
    !accessors.is_empty() && accessors.iter().all(|a| tokens(a).last().is_some_and(|t| t == ";") && child(a, "accessor_body").is_none_or(|body| text(body) == ";"))
}

/// `member = parameter;` or `this.member = parameter;`.
fn copies_parameter(node: &SyntaxNode, parameters: &[String], declared: &[String]) -> bool {
    let node = statement(node);
    let Some(assignment) = child(node, "statement_expression").and_then(|e| sole_descendant(e, "expression")).filter(|e| is_assignment(e)) else { return false };
    let target = tokens(&assignment.children[0]);
    let member = match target.as_slice() {
        [name] => name,
        [this, dot, name] if this == "this" && dot == "." => name,
        _ => return false,
    };
    let value = tokens(&assignment.children[2]);
    tokens(&assignment.children[1]) == ["="] && declared.contains(member) && matches!(value.as_slice(), [p] if parameters.contains(p))
}
