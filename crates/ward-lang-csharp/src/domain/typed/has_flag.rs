//! `has-flag-wrong-enum-argument`: `Enum.HasFlag` called with a value of another enum than the
//! receiver's, which throws when it runs. Both types must be enums this file declares.

use super::library::{FACT_KINDS, member_calls, type_of};
use crate::domain::syntax::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("has-flag-wrong-enum-argument", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut names = Vec::new();
    enums(root, &mut names);
    let declared = |ty: &TypeRef| ty.array_depth == 0 && names.iter().filter(|n| ty.name == **n || ty.name.ends_with(&format!(".{n}"))).count() == 1;
    member_calls(root)
        .into_iter()
        .filter(|c| c.name == "HasFlag" && c.args.len() == 1)
        .filter(|c| matches!((type_of(types, c.receiver), type_of(types, c.args[0])), (Some(r), Some(a)) if declared(r) && declared(a) && r.name != a.name))
        .map(|c| c.node.span)
        .collect()
}

fn enums(node: &SyntaxNode, names: &mut Vec<String>) {
    if node.kind == "enum_declaration" && let Some(name) = child(node, "identifier") {
        names.push(text(name));
    }
    node.children.iter().for_each(|c| enums(c, names));
}
