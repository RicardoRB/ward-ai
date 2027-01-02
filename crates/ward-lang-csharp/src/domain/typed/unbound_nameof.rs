//! `unbound-generic-in-nameof`: `nameof` of a generic type written with type arguments, which the
//! name does not use. C# 14 allows the empty argument list, `nameof(List<>)`, so a project that
//! compiles with an older or an unknown version reports nothing.

use super::project::{CSHARP_14, built_lang_major};
use super::shaped::shaped;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("unbound-generic-in-nameof", (&[], &[FactKind::Type], find)),
];

const SHAPES: [&str; 1] = ["(primary_expression 'nameof' '(' (argument_list (argument (simple_name _ (type_argument_list '<' (type_argument ..) .. '>')))) ')')"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if built_lang_major(types) >= Some(CSHARP_14) { shaped(root, "primary_expression", &SHAPES) } else { Vec::new() }
}
