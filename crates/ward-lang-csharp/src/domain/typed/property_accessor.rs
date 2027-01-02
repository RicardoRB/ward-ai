//! `simple-property-accessor`: a property accessor that only returns `field` (`get { return field; }`,
//! `get => field;`) or only assigns `value` to it (`set { field = value; }`, `set => field = value;`,
//! the same with `init`). An automatic accessor (`get;`, `set;`) says the same. `field` is a keyword
//! from C# 14, so the project must compile with that version; an unknown version gives no finding.

use super::project::{CSHARP_14, lang_major};
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("simple-property-accessor", (KINDS, &[FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["property_declaration"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if lang_major(types) >= Some(CSHARP_14) {
        visit(root, &mut found);
    }
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "property_declaration"
        && let Some(body) = child(node, "property_body")
    {
        found.extend(children(body, "accessor_declaration").filter(|a| is_simple(a)).map(|a| a.span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn is_simple(accessor: &SyntaxNode) -> bool {
    let (Some(keyword), Some(body)) = (child(accessor, "accessor_keyword"), child(accessor, "accessor_body")) else { return false };
    let (keyword, body) = (text(keyword), text(body));
    match keyword.as_str() {
        "get" => matches!(body.as_str(), "{returnfield;}" | "=>field;"),
        "set" | "init" => matches!(body.as_str(), "{field=value;}" | "=>field=value;"),
        _ => false,
    }
}
