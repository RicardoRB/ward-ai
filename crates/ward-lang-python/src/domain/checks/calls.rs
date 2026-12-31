//! `min` and `max` calls that one call replaces.
use super::helpers::{of_kinds, unwrap_any};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

/// The arguments of a call of `name`, when the node is one.
/// `suffixed` lets the node go on after the call.
fn arguments_of<'t>(node: &'t SyntaxNode, name: &str, suffixed: bool) -> Option<Vec<&'t SyntaxNode>> {
    // what follows the call, as in `max(a, b).real`, changes nothing of the call
    let [function, trailer, rest @ ..] = node.children.as_slice() else { return None };
    let [open, listed, _] = trailer.children.as_slice() else { return None };
    if text(function) != name || text(open) != "(" || !(suffixed || rest.is_empty()) {
        return None;
    }
    Some(if listed.kind == "arglist" {
        listed.children.iter().filter(|part| text(part) != ",").collect()
    } else {
        vec![listed]
    })
}

/// The value of the keyword argument `name`, as written.
fn keyword(arguments: &[&SyntaxNode], name: &str) -> Option<String> {
    arguments.iter().find_map(|argument| {
        let [written, equals, value] = argument.children.as_slice() else { return None };
        (text(written) == name && text(equals) == "=").then(|| text(value))
    })
}

/// Whether one call with all the values answers as `outer` with `inner` inside it does: both order
/// by the same `key`, and neither has a `default` for an empty input.
fn merges(outer: &[&SyntaxNode], inner: &[&SyntaxNode]) -> bool {
    let plain = |arguments: &[&SyntaxNode]| keyword(arguments, "default").is_none();
    plain(outer) && plain(inner) && keyword(outer, "key") == keyword(inner, "key")
}

/// A `min` or `max` call with a call of the same function among its arguments.
#[must_use]
pub fn nested_min_max(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            ["min", "max"].iter().any(|name| {
                arguments_of(visit.node, name, true).is_some_and(|outer| {
                    outer.iter().any(|argument| {
                        arguments_of(unwrap_any(argument), name, false).is_some_and(|inner| merges(&outer, &inner))
                    })
                })
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
