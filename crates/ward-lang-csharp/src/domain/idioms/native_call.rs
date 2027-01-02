//! `string-builder-parameter-in-native-call`: an `extern` method imported with `DllImport` that
//! takes a `StringBuilder` parameter. The marshaller copies the builder both ways, so the
//! parameter is better a character buffer. The parameter is reported.

use crate::domain::syntax::{child, children, text};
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
        let method = child(node, "member_body").and_then(|body| child(body, "method_declaration"));
        let parameters = method.and_then(|m| child(m, "parameter_list")).into_iter().flat_map(|list| children(list, "parameter"));
        found.extend(parameters.filter(|p| child(p, "type_").map(text).is_some_and(|t| t == "StringBuilder" || t == "System.Text.StringBuilder")).map(|p| p.span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

fn is_import(member: &SyntaxNode) -> bool {
    children(member, "modifier").any(|m| text(m) == "extern") && children(member, "attributes").any(|a| text(a).contains("DllImport"))
}
