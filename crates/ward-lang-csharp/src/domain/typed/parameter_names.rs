//! `parameter-name-differs-from-base`: an override of an externally visible class names a
//! parameter differently from every base method of the same signature. The report is on the
//! first parameter whose name no base method uses at its position. A base method whose parameter names the facts do not give (a
//! library method) decides nothing.

use super::tree::{Member, type_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("parameter-name-differs-from-base", (&["class_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| d.node.kind == "class_declaration" && d.externally_visible) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        let overrides = decl.members.iter().filter(|m| m.body.kind == "method_declaration" && m.mods.contains("override") && (m.mods.contains("public") || m.mods.contains("protected")));
        found.extend(overrides.filter_map(|m| differing_parameter(m, members)));
    }
    found
}

/// The identifier of the first parameter of the override whose name no base method of the same
/// signature uses at its position, when no base method has all the names.
fn differing_parameter(method: &Member<'_>, members: &TypeMembers) -> Option<Span> {
    let name = name_text(child(method.body, "member_name")?);
    let written: Vec<(String, Span)> = children(child(method.body, "parameter_list")?, "parameter").map(|p| Some((text(child(p, "identifier")?), child(p, "identifier")?.span))).collect::<Option<_>>()?;
    let names: Vec<&str> = written.iter().map(|(n, _)| n.as_str()).collect();
    let own = members.methods.iter().find(|m| m.name == name && m.is_override == Some(true) && same_names(m, &names))?;
    let bases: Vec<&CallTarget> = members.inherited_methods.iter().filter(|m| m.name == name && m.parameters == own.parameters).collect();
    if bases.is_empty() || bases.iter().any(|b| b.parameter_names.len() != names.len()) || bases.iter().any(|b| same_names(b, &names)) {
        return None;
    }
    written.iter().enumerate().find(|(i, (own, _))| bases.iter().all(|b| b.parameter_names[*i] != *own)).map(|(_, (_, span))| *span)
}

fn same_names(method: &CallTarget, names: &[&str]) -> bool {
    method.parameter_names.iter().map(String::as_str).eq(names.iter().copied())
}
