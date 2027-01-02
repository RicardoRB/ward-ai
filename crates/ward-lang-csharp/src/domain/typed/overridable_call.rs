//! `overridable-call-in-constructor`: the constructor of an unsealed class calls, on `this`, a
//! method that a derived class may override. The call must resolve to a method the type facts
//! know to be virtual, or to an override that is not sealed, declared by the class or one of its
//! ancestors.

use super::tree::{DEFERRED, TypeDecl, type_declarations};
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("overridable-call-in-constructor", (&["class_declaration", "primary_expression"], &[FactKind::Members, FactKind::Call], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "class_declaration" && !d.mods.contains("sealed") && !d.mods.contains("static")) {
        check_class(decl, types, &mut found);
    }
    found
}

fn check_class(decl: &TypeDecl<'_>, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    let Some(members) = types.members_of(&decl.node.span) else { return };
    let Some(own) = members.methods.iter().find_map(|m| m.declaring_type.as_ref()) else { return };
    let owners = std::iter::once(&own.name).chain(members.ancestors.iter().map(|a| &a.name)).collect::<Vec<_>>();
    for member in decl.members.iter().filter(|m| m.body.kind == "constructor_declaration" && !m.mods.contains("static")) {
        calls(member.body, types, &mut |call, target| {
            if target.declaring_type.as_ref().is_some_and(|t| owners.contains(&&t.name)) && overridable(target) {
                found.push(call.span);
            }
        });
    }
}

/// A method that a derived class can replace: `virtual`, or an `override` that is not `sealed`.
fn overridable(target: &CallTarget) -> bool {
    !target.is_static
        && (target.is_virtual == Some(true) || target.is_override == Some(true) && target.is_sealed == Some(false))
        && target.accessibility != Some(ward_analysis_api::domain::types::Accessibility::Private)
}

/// Calls the closure for each call on `this` in `node`, left out of what runs later.
fn calls<'a>(node: &'a SyntaxNode, types: &UnitTypeFacts, visit: &mut dyn FnMut(&'a SyntaxNode, &CallTarget)) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "primary_expression" && on_this(node) && let Some(target) = types.call_target(&node.span) {
        visit(node, target);
    }
    node.children.iter().for_each(|c| calls(c, types, visit));
}

/// `Name(...)` or `this.Name(...)`.
fn on_this(call: &SyntaxNode) -> bool {
    let [callee, open, ..] = call.children.as_slice() else { return false };
    if text(open) != "(" {
        return false;
    }
    match callee.children.as_slice() {
        [only] if only.kind == "simple_name" => true,
        _ => matches!(callee.children.as_slice(), [receiver, dot, name] if receiver.children.first().is_some_and(|r| r.kind == "this_access") && text(dot) == "." && name.kind == "identifier"),
    }
}
