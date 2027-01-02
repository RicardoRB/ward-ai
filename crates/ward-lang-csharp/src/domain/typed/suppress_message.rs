//! `global-suppress-message-invalid`: an assembly or module `SuppressMessage` whose `Scope` is not
//! one the compiler knows (`module`, `namespace`, `namespaceanddescendants`, `resource`, `type`,
//! `member`), or whose `Scope = "member"` target is written in the legacy `Type.#Member` form
//! instead of a documentation ID (`~M:Ns.Type.Member`). Whether a target names a symbol that
//! exists needs the compilation, so it is not decided here.

use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("global-suppress-message-invalid", invalid_global_suppression),
];

const SCOPES: [&str; 6] = ["module", "namespace", "namespaceanddescendants", "resource", "type", "member"];
const NAMES: [&str; 4] = ["SuppressMessage", "SuppressMessageAttribute", "System.Diagnostics.CodeAnalysis.SuppressMessage", "System.Diagnostics.CodeAnalysis.SuppressMessageAttribute"];

pub(crate) fn invalid_global_suppression(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "global_attribute_section" && child(node, "global_attribute_target_specifier").is_some_and(|t| matches!(text(t).as_str(), "assembly:" | "module:")) {
        let attributes = child(node, "attribute_list").into_iter().flat_map(|l| children(l, "attribute"));
        found.extend(attributes.filter(|a| invalid(a)).map(|a| a.span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The string a named argument `name = "..."` of the attribute gives.
fn named(attribute: &SyntaxNode, name: &str) -> Option<String> {
    let arguments = child(attribute, "attribute_arguments")?;
    let argument = children(arguments, "attribute_argument").find(|a| child(a, "identifier").is_some_and(|i| text(i) == name))?;
    let value = text(argument.children.last()?);
    value.strip_prefix('"')?.strip_suffix('"').filter(|v| !v.contains(['"', '\\'])).map(str::to_owned)
}

fn invalid(attribute: &SyntaxNode) -> bool {
    if !child(attribute, "attribute_name").is_some_and(|n| NAMES.contains(&text(n).as_str())) {
        return false;
    }
    let scope = named(attribute, "Scope").map(|s| s.to_ascii_lowercase());
    let legacy = scope.as_deref() == Some("member") && named(attribute, "Target").is_some_and(|t| !t.starts_with('~') && t.contains('#'));
    legacy || scope.is_some_and(|s| !SCOPES.contains(&s.as_str()))
}
