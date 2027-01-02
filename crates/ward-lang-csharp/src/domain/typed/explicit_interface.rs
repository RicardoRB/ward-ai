//! `explicit-interface-without-visible-alternative`: an externally visible, unsealed class
//! implements a method of a public interface explicitly, and neither it nor a base class has a
//! public or protected method of the same name, so a derived class cannot call the
//! implementation. `Dispose` is left out, as the rule leaves it out when `Close` or
//! `Dispose(bool)` is visible.

use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{Accessibility, TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("explicit-interface-without-visible-alternative", (&["class_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let all = type_declarations(root);
    let mut found = Vec::new();
    for decl in all.iter().filter(|d| d.node.kind == "class_declaration" && d.externally_visible && !d.mods.contains("sealed") && !d.mods.contains("static")) {
        let Some(members) = types.members_of(&decl.node.span).filter(|m| m.unresolved_methods == 0) else { continue };
        check_class(decl, &all, members, &mut found);
    }
    found
}

fn check_class(decl: &TypeDecl<'_>, all: &[TypeDecl<'_>], members: &TypeMembers, found: &mut Vec<Span>) {
    for member in decl.members.iter().filter(|m| m.body.kind == "method_declaration") {
        let Some((interface, name)) = explicit_name(member.body) else { continue };
        if name == "Dispose" || !public_interface(&interface, all, members) || has_alternative(decl, all, members, &name) {
            continue;
        }
        found.push(member.body.span);
    }
}

/// The interface and the method of `IFoo.Bar`, written as a member name.
fn explicit_name(method: &SyntaxNode) -> Option<(String, String)> {
    let name = child(method, "member_name")?;
    let ids: Vec<String> = children(name, "identifier").map(text).collect();
    (ids.len() >= 2 && name.children.iter().any(|c| text(c) == ".")).then(|| (ids[ids.len() - 2].clone(), ids[ids.len() - 1].clone()))
}

fn simple(name: &str) -> &str {
    let bare = name.split(['`', '<']).next().unwrap_or(name);
    bare.rsplit('.').next().unwrap_or(bare)
}

/// An interface the unit declares as externally visible, or a library interface the class lists.
fn public_interface(interface: &str, all: &[TypeDecl<'_>], members: &TypeMembers) -> bool {
    let declared: Vec<&TypeDecl<'_>> = all.iter().filter(|d| d.node.kind == "interface_declaration" && d.name == interface).collect();
    if let [only] = declared.as_slice() {
        return only.externally_visible;
    }
    declared.is_empty() && members.ancestors.iter().any(|a| a.name.starts_with("System.") && simple(&a.name) == interface)
}

fn has_alternative(decl: &TypeDecl<'_>, all: &[TypeDecl<'_>], members: &TypeMembers, name: &str) -> bool {
    // A method an interface declares is no alternative; a library method is taken for one, which stays silent.
    let from_interface = |owner: &str| all.iter().any(|d| d.node.kind == "interface_declaration" && d.name == simple(owner));
    let visible = |mods: &std::collections::BTreeSet<String>| mods.contains("public") || mods.contains("protected");
    let own = decl.members.iter().any(|m| m.body.kind == "method_declaration" && visible(&m.mods) && name_of_method(m.body) == name);
    own || members.inherited_methods.iter().any(|m| m.name == name && !m.declaring_type.as_ref().is_some_and(|t| from_interface(&t.name)) && matches!(m.accessibility, Some(Accessibility::Public | Accessibility::Protected | Accessibility::ProtectedInternal)))
}

fn name_of_method(method: &SyntaxNode) -> String {
    child(method, "member_name").map(name_text).unwrap_or_default()
}
