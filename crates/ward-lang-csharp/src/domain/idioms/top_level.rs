//! `top-level-statements-preferred`: a type directly in the file whose only member is the static
//! `Main` entry point (no parameters, or one `string[]`; returning nothing, an `int`, a `Task` or
//! a `Task<int>`). The body of `Main` can stand as top-level statements. `Main` is reported.

use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("top-level-statements-preferred", top_level_statements_preferred),
];

#[must_use]
pub fn top_level_statements_preferred(root: &SyntaxNode) -> Vec<Span> {
    let Some(unit) = child(root, "compilation_unit") else { return Vec::new() };
    children(unit, "namespace_member_declaration").filter_map(|m| child(m, "type_declaration")).filter_map(entry_point_only).collect()
}

fn entry_point_only(declaration: &SyntaxNode) -> Option<Span> {
    let class = child(child(declaration, "type_declaration_body")?, "class_declaration")?;
    let members: Vec<&SyntaxNode> = child(class, "class_body")?.children.iter().filter(|c| c.kind == "member_declaration").collect();
    let [only] = members.as_slice() else { return None };
    let method = child(child(only, "member_body")?, "method_declaration")?;
    let statics = children(only, "modifier").any(|m| text(m) == "static");
    let name = child(method, "member_name")?;
    let returned = child(method, "return_type").map(text)?;
    let parameters: Vec<String> = child(method, "parameter_list").into_iter().flat_map(|l| children(l, "parameter")).filter_map(|p| child(p, "type_")).map(text).collect();
    let generic = child(name, "type_argument_list").is_some();
    let fits = statics && !generic && name_text(name) == "Main" && ["void", "int", "Task", "Task<int>"].contains(&returned.as_str()) && (parameters.is_empty() || parameters == ["string[]"]);
    fits.then_some(name.span)
}
