//! `sealed-method-for-private-interface`: a visible class that others can derive from and that
//! implements, with a public `virtual` method, a method of an interface the project declares and
//! keeps out of view (not `public`). Code outside the assembly can derive from the class and
//! override the method, which the assembly treats as its own. The interface is read from the same
//! file, and the class must list it among its known ancestors.

use super::callback_calls::signature;
use super::tree::{TypeDecl, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("sealed-method-for-private-interface", (&["class_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let decls = type_declarations(root);
    let hidden: Vec<&TypeDecl<'_>> = decls.iter().filter(|d| d.node.kind == "interface_declaration" && !d.externally_visible).collect();
    let mut found = Vec::new();
    for decl in decls.iter().filter(|d| d.node.kind == "class_declaration" && d.externally_visible && inheritable(d)) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        for interface in hidden.iter().filter(|i| members.ancestors.iter().any(|a| a.name.rsplit('.').next() == Some(i.name.as_str()))) {
            let required: Vec<(String, usize)> = interface.members.iter().filter(|m| m.body.kind == "method_declaration").map(|m| signature(m.body)).collect();
            found.extend(decl.members.iter().filter(|m| m.body.kind == "method_declaration" && m.mods.contains("public") && m.mods.contains("virtual") && required.contains(&signature(m.body))).map(|m| m.body.span));
        }
    }
    found
}

/// Not sealed or static, and with a constructor a derived class can call.
fn inheritable(decl: &TypeDecl<'_>) -> bool {
    if decl.mods.contains("sealed") || decl.mods.contains("static") {
        return false;
    }
    let mut constructors = decl.members.iter().filter(|m| m.body.kind == "constructor_declaration" && !m.mods.contains("static")).peekable();
    constructors.peek().is_none() || constructors.any(|m| m.mods.contains("public") || m.mods.contains("protected"))
}
