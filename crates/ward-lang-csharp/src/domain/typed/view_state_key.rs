//! `view-state-user-key-missing`: a class whose direct base class is `System.Web.UI.Page` and
//! that never assigns `ViewStateUserKey`, in `OnInit`, `Page_Init` or anywhere else of its body.
//! A class with another base is left out, because the key may be set by that base; an abstract
//! class is left out, because its subclasses may set it.

use super::tree::type_declarations;
use crate::domain::syntax::{is_assignment, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("view-state-user-key-missing", (KINDS, &[FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration"];
const PAGE: &str = "System.Web.UI.Page";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .iter()
        .filter(|d| d.node.kind == "class_declaration" && !d.mods.contains("abstract"))
        .filter(|d| types.members_of(&d.node.span).and_then(|m| m.base_class.as_ref()).is_some_and(|base| base.name == PAGE))
        .filter(|d| !sets_key(d.node))
        .map(|d| d.node.span)
        .collect()
}

/// Whether the node or one below it assigns `ViewStateUserKey`, bare or through `this` or `Page`.
fn sets_key(node: &SyntaxNode) -> bool {
    (is_assignment(node) && matches!(text(&node.children[0]).as_str(), "ViewStateUserKey" | "this.ViewStateUserKey" | "base.ViewStateUserKey" | "Page.ViewStateUserKey"))
        || node.children.iter().any(sets_key)
}
