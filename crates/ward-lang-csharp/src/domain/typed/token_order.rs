//! `cancellation-token-not-last`: a `CancellationToken` or `CancellationToken?` parameter followed by a parameter that is
//! none of: another token, optional, `ref`, `out` or `params`. The .NET documentation of CA1068
//! (MIT) leaves out a token followed only by optional parameters, because the compiler requires
//! them to come last, and a token followed by `ref` or `out` parameters, which carry outputs. A
//! method whose last such parameter is a token reports nothing, also when an earlier one is a
//! token as well. The finding sits on the token parameter.

use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("cancellation-token-not-last", cancellation_token_not_last),
];

const TOKEN_TYPES: [&str; 2] = ["CancellationToken", "System.Threading.CancellationToken"];

/// The token parameters that are not at the end of their parameter list.
#[must_use]
pub fn cancellation_token_not_last(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    lists(root, &mut found);
    found
}

fn lists(node: &SyntaxNode, found: &mut Vec<Span>) {
    if node.kind == "parameter_list" {
        misplaced(node, found);
    }
    node.children.iter().for_each(|c| lists(c, found));
}

fn misplaced(list: &SyntaxNode, found: &mut Vec<Span>) {
    let parameters: Vec<&SyntaxNode> = children(list, "parameter").collect();
    let kept = parameters.len() - parameters.iter().rev().take_while(|p| exempt(p)).count();
    let leading = &parameters[..kept];
    if leading.last().is_some_and(|p| !is_token(p)) {
        found.extend(leading.iter().filter(|p| is_token(p)).map(|p| p.span));
    }
}

fn is_token(parameter: &SyntaxNode) -> bool {
    child(parameter, "type_").is_some_and(|t| TOKEN_TYPES.contains(&text(t).trim_end_matches('?')))
}

/// A parameter that may follow a token: optional, `ref`, `out` or `params`.
fn exempt(parameter: &SyntaxNode) -> bool {
    child(parameter, "default_argument").is_some() || children(parameter, "parameter_modifier").any(|m| matches!(text(m).as_str(), "ref" | "out" | "params"))
}
