//! `top-level-statements-preferred`: a type directly in the file whose only member is the static
//! `Main` entry point (no parameters, or one `string[]`; returning nothing, an `int`, a `Task` or
//! a `Task<int>`). The body of `Main` can stand as top-level statements. `Main` is reported.

use crate::domain::syntax::{name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("top-level-statements-preferred", top_level_statements_preferred),
];

#[must_use]
pub fn top_level_statements_preferred(root: &SyntaxNode) -> Vec<Span> {
    let Some(unit) = root.child("compilation_unit") else { return Vec::new() };
    unit.children_of("namespace_member_declaration").filter_map(|m| m.child("type_declaration")).filter_map(entry_point_only).collect()
}

fn entry_point_only(declaration: &SyntaxNode) -> Option<Span> {
    let class = declaration.child("type_declaration_body")?.child("class_declaration")?;
    let members: Vec<&SyntaxNode> = class.child("class_body")?.children.iter().filter(|c| c.kind == "member_declaration").collect();
    let [only] = members.as_slice() else { return None };
    let method = only.child("member_body")?.child("method_declaration")?;
    let statics = only.children_of("modifier").any(|m| text(m) == "static");
    let name = method.child("member_name")?;
    let returned = method.child("return_type").map(text)?;
    let parameters: Vec<String> = method.child("parameter_list").into_iter().flat_map(|l| l.children_of("parameter")).filter_map(|p| p.child("type_")).map(text).collect();
    let generic = name.child("type_argument_list").is_some();
    let fits = statics && !generic && name_text(name) == "Main" && ["void", "int", "Task", "Task<int>"].contains(&returned.as_str()) && (parameters.is_empty() || parameters == ["string[]"]);
    fits.then_some(name.span)
}
