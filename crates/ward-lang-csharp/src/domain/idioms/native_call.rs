//! `string-builder-parameter-in-native-call`: an `extern` method imported with `DllImport` that
//! takes a `StringBuilder` parameter. The marshaller copies the builder both ways, so the
//! parameter is better a character buffer. The parameter is reported.

use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("string-builder-parameter-in-native-call", string_builder_parameter_in_native_call),
];

#[must_use]
pub fn string_builder_parameter_in_native_call(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "member_declaration" && is_import(node) {
        let method = node.child("member_body").and_then(|body| body.child("method_declaration"));
        let parameters = method.and_then(|m| m.child("parameter_list")).into_iter().flat_map(|list| list.children_of("parameter"));
        found.extend(parameters.filter(|p| p.child("type_").map(text).is_some_and(|t| t == "StringBuilder" || t == "System.Text.StringBuilder")).map(|p| p.span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn is_import(member: &SyntaxNode) -> bool {
    member.children_of("modifier").any(|m| text(m) == "extern") && member.children_of("attributes").any(|a| text(a).contains("DllImport"))
}
