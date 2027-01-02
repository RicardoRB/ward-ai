//! `dynamic-interface-castable-implementation`: an interface marked
//! `[DynamicInterfaceCastableImplementation]` stands in for an interface that a type which
//! implements `IDynamicInterfaceCastable` does not list in its metadata. Two shapes break it: an
//! abstract method of an inherited interface that the marked interface does not implement
//! explicitly (`void IBase.Name() { ... }`), reported at the interface name, and a method, property or event the
//! marked interface adds that is neither an explicit implementation nor `static`, reported at the
//! member. The inherited methods must come from the facts, so an unknown base reports nothing.

use super::serialized::has_attribute;
use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("dynamic-interface-castable-implementation", (KINDS, &[FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["interface_declaration"];
const MARKER: &str = "DynamicInterfaceCastableImplementation";
const MEMBERS: [&str; 3] = ["method_declaration", "property_declaration", "event_declaration"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "interface_declaration") {
        let Some(members) = types.members_of(&decl.node.span).filter(|m| has_attribute(&m.annotations, MARKER)) else { continue };
        if members.inherited_methods.iter().any(|inherited| unimplemented(inherited, decl)) {
            found.push(decl.name_span());
        }
        found.extend(decl.members.iter().filter(|m| not_static_or_explicit(m)).map(|m| m.body.span));
    }
    found
}

/// Whether `inherited` is an abstract instance method that `decl` has no explicit implementation of.
fn unimplemented(inherited: &CallTarget, decl: &TypeDecl<'_>) -> bool {
    let Some(owner) = inherited.declaring_type.as_ref().map(|t| simple(&t.name)) else { return false };
    inherited.is_abstract == Some(true) && !inherited.is_static && !decl.members.iter().any(|m| implements(m, &owner, &inherited.name))
}

/// Whether the member is written `Owner.name`, with the owner's type arguments left out.
fn implements(member: &Member<'_>, owner: &str, name: &str) -> bool {
    let Some(written) = member_name(member) else { return false };
    let Some((qualifier, last)) = written.rsplit_once('.') else { return false };
    last == name && simple(&without_arguments(qualifier)) == owner
}

fn not_static_or_explicit(member: &Member<'_>) -> bool {
    MEMBERS.contains(&member.body.kind.as_str()) && !member.mods.contains("static") && !member.mods.contains("private") && !member_name(member).is_some_and(|name| name.contains('.'))
}

/// The written name of a member, with the explicit interface it names.
fn member_name(member: &Member<'_>) -> Option<String> {
    child(member.body, "member_name").or_else(|| child(member.body, "variable_declarators")).map(text)
}

fn without_arguments(written: &str) -> String {
    let mut depth = 0_usize;
    written
        .chars()
        .filter(|c| {
            match c {
                '<' => depth += 1,
                '>' => depth = depth.saturating_sub(1),
                _ => return depth == 0,
            }
            false
        })
        .collect()
}

/// The last dotted part of a name.
fn simple(name: &str) -> String {
    name.rsplit('.').next().unwrap_or(name).to_owned()
}
