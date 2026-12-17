//! `auto-property-preferred`: a property with a getter that returns a private field and a setter
//! (or `init`) that assigns it from `value`, when nothing else in the file names the field and
//! its type is the property's. An automatic property says the same. The type must not be partial.

use crate::domain::syntax::tokens;
use crate::domain::syntax::{child, children, text};
use crate::domain::typed::{Member, TypeDecl, count, mentions, type_declarations};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

#[must_use]
pub fn auto_property_preferred(root: &SyntaxNode) -> Vec<Span> {
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut interpolated = Vec::new();
    count(root, &mut names, &mut interpolated);
    let all = type_declarations(root);
    let mut found = Vec::new();
    for decl in all.iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !all.iter().any(|o| o.mods.contains("partial") && o.node.span.start_offset() <= d.node.span.start_offset() && d.node.span.end_offset() <= o.node.span.end_offset())) {
        for property in decl.members.iter().filter(|m| m.body.kind == "property_declaration" && !m.attributed && !m.mods.contains("abstract") && !m.mods.contains("extern")) {
            let Some(field) = backing_field(property.body) else { continue };
            let uses = property_uses(property.body, &field);
            let alone = names.get(&field).copied() == Some(1 + uses) && !interpolated.iter().any(|s| mentions(s, &field));
            if alone && matching_field(decl, property, &field) {
                found.extend(child(property.body, "member_name").map(|n| n.span));
            }
        }
    }
    found
}

/// The field a property reads in its getter and assigns from `value` in its setter.
fn backing_field(property: &SyntaxNode) -> Option<String> {
    let body = child(property, "property_body")?;
    let accessors: Vec<&SyntaxNode> = children(body, "accessor_declaration").collect();
    let [getter, setter] = accessors.as_slice() else { return None };
    let (get, set) = (tokens(getter), tokens(setter));
    let field = read_field(&get)?;
    (["set", "init"].contains(&set[0].as_str()) && write_field(&set).as_deref() == Some(field.as_str())).then_some(field)
}

/// `get { return f; }`, `get => f;` and the same with `this.`.
fn read_field(get: &[String]) -> Option<String> {
    let strs: Vec<&str> = get.iter().map(String::as_str).collect();
    match strs.as_slice() {
        ["get", "{", "return", "this", ".", f, ";", "}"] | ["get", "=>", "this", ".", f, ";"] | ["get", "{", "return", f, ";", "}"] | ["get", "=>", f, ";"] => Some((*f).to_owned()),
        _ => None,
    }
}

/// `set { f = value; }`, `set => f = value;` and the same with `this.` and `init`.
fn write_field(set: &[String]) -> Option<String> {
    let strs: Vec<&str> = set.iter().map(String::as_str).collect();
    match strs.as_slice() {
        [_, "{", "this", ".", f, "=", "value", ";", "}"] | [_, "=>", "this", ".", f, "=", "value", ";"] | [_, "{", f, "=", "value", ";", "}"] | [_, "=>", f, "=", "value", ";"] => Some((*f).to_owned()),
        _ => None,
    }
}

fn property_uses(property: &SyntaxNode, field: &str) -> usize {
    let mut names = HashMap::new();
    count(property, &mut names, &mut Vec::new());
    names.get(field).copied().unwrap_or(0)
}

/// The field is the type's own, private, with no attribute, no initializer, no sibling declarator
/// and the property's type and staticness.
fn matching_field(decl: &TypeDecl<'_>, property: &Member<'_>, field: &str) -> bool {
    decl.members.iter().any(|m| {
        let named = |d: &SyntaxNode| child(d, "identifier").is_some_and(|i| text(i) == field);
        let declarators: Vec<&SyntaxNode> = child(m.body, "variable_declarators").into_iter().flat_map(|l| children(l, "variable_declarator")).collect();
        m.body.kind == "field_declaration"
            && !m.attributed
            && !["public", "protected", "internal", "const", "readonly", "volatile"].iter().any(|x| m.mods.contains(*x))
            && m.mods.contains("static") == property.mods.contains("static")
            && matches!(declarators.as_slice(), [d] if named(d) && !d.children.iter().any(|c| text(c) == "="))
            && child(m.body, "type_").map(text) == child(property.body, "type_").map(text)
    })
}
