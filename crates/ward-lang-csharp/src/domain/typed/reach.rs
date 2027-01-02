//! The rules that need what the whole project does with a type: an internal class that no type
//! derives from (`internal-type-not-sealed`), an internal class that nothing instantiates
//! (`uninstantiated-internal-class`) and a public type named like a namespace of the framework
//! (`type-name-matches-namespace`). A project that shows its internals to another assembly, a type
//! with an unknown base, and a `new()` that takes an unstated type all silence them.

use super::tree::{TypeDecl, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeMembers, TypeReach, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("internal-type-not-sealed", (KINDS, &[FactKind::Members], not_sealed)),
    ("uninstantiated-internal-class", (KINDS, &[FactKind::Members], uninstantiated)),
    ("type-name-matches-namespace", (KINDS, &[FactKind::Members], named_like_namespace)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "union_declaration", "interface_declaration", "enum_declaration", "record_declaration", "delegate_declaration"];

/// An internal class: not visible outside the assembly and not a kind that cannot be made or sealed.
struct Internal<'a> {
    decl: TypeDecl<'a>,
    members: &'a TypeMembers,
    reach: TypeReach,
}

fn internal_classes<'a>(root: &'a SyntaxNode, types: &'a UnitTypeFacts) -> impl Iterator<Item = Internal<'a>> {
    type_declarations(root).into_iter().filter_map(|decl| {
        let plain = decl.node.kind == "class_declaration" && !decl.externally_visible && !["static", "abstract", "sealed", "partial"].iter().any(|word| decl.mods.contains(*word));
        let members = types.members_of(&decl.node.span).filter(|_| plain)?;
        let reach = types.reach_of(&decl.node.span).filter(|reach| !reach.internals_visible)?;
        Some(Internal { decl, members, reach })
    })
}

/// Whether a member needs an unsealed class or is found by name or attribute.
fn needs_open_class(decl: &TypeDecl<'_>) -> bool {
    decl.members.iter().any(|m| m.attributed || ["virtual", "abstract", "protected"].iter().any(|word| m.mods.contains(*word)))
}

pub(super) fn not_sealed(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    internal_classes(root, types).filter(|c| !c.reach.instances.derived && !needs_open_class(&c.decl)).map(|c| c.decl.name_span()).collect()
}

pub(super) fn uninstantiated(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    internal_classes(root, types).filter(|c| !c.reach.instances.constructed && !c.reach.instances.derived && is_plain(c)).map(|c| c.decl.name_span()).collect()
}

/// Whether nothing but the project could make the class: no attribute, no framework base or
/// interface, and not the class of the entry point.
fn is_plain(class: &Internal<'_>) -> bool {
    let own = class.members.ancestors.iter().all(|a| a.name == "System.Object" || !a.name.starts_with("System.") && !a.name.starts_with("Microsoft."));
    let entry = class.members.methods.iter().any(|m| m.name == "Main");
    own && !entry && class.members.annotations.is_empty() && !class.decl.members.iter().any(|m| m.attributed)
}

pub(super) fn named_like_namespace(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let matches = |decl: &TypeDecl<'_>| decl.externally_visible && types.reach_of(&decl.node.span).is_some_and(|reach| reach.named_like_framework_namespace);
    type_declarations(root).into_iter().filter(matches).map(|d| d.name_span()).collect()
}
