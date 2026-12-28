//! `zip` without `strict=`. Over an endless iterator `strict=True` would always raise, so such a
//! call is left alone when the imports of the file show that the iterator is one of `itertools`.
use super::batch14::{callee_path, is_keyword, is_splat, parse_call, rebound};
use super::helpers::of_kinds;
use super::local_bindings::binding;
use super::resolved_calls::Names;
use super::support::Hit;
use crate::domain::syntax::{BRACKETED_PARTS, children, plain_name, text, unwrap};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

/// A call of `zip` that neither says `strict=` nor reads an endless iterator.
pub fn zip_without_strict(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let names = Names::of(root, unit);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| {
            zip_arguments(visit.node).is_some_and(|arguments| {
                !arguments.iter().any(|argument| says_strict(argument) || endless(root, visit, argument, &names))
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// The `argument` nodes of a call written `zip(...)`.
fn zip_arguments(node: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let [callee, call, ..] = node.children.as_slice() else { return None };
    let is_zip = plain_name(callee).is_some_and(|name| crate::domain::syntax::identifier(name) == "zip");
    if !is_zip || call.children.first().map_or("", text) != "(" {
        return None;
    }
    if call.children.len() < BRACKETED_PARTS {
        return Some(Vec::new());
    }
    let inside = &call.children[1];
    Some(if inside.kind == "arglist" { children(inside, "argument") } else { vec![inside] })
}

fn says_strict(argument: &SyntaxNode) -> bool {
    argument.kind == "argument"
        && argument.children.len() > 1
        && crate::domain::syntax::first_text(&argument.children[0]) == "strict"
        && text(&argument.children[1]) == "="
}

/// Whether a positional argument is an endless iterator, or a name that only holds one.
fn endless<'t>(root: &'t SyntaxNode, visit: &Visit<'t>, argument: &'t SyntaxNode, names: &Names) -> bool {
    let value = if argument.kind == "argument" && argument.children.len() == 1 { &argument.children[0] } else { argument };
    let value = unwrap(value);
    if value.kind != "name" {
        return endless_call(visit, value, names);
    }
    let name = crate::domain::syntax::identifier(value);
    binding(root, &visit.ancestors, &name).is_some_and(|bound| {
        bound.parameter.is_none()
            && !bound.other
            && bound.unpacked.is_empty()
            && !bound.values.is_empty()
            && bound.values.iter().all(|held| endless_call(visit, unwrap(held), names))
    })
}

/// Whether `node` is `itertools.count(...)`, `itertools.cycle(...)` or `itertools.repeat(x)`
/// without `times`.
fn endless_call(visit: &Visit<'_>, node: &SyntaxNode, names: &Names) -> bool {
    let Some(path) = callee_path(node) else { return false };
    let Some(call) = parse_call(node) else { return false };
    if !call.after.is_empty() || rebound(visit, &call.path) {
        return false;
    }
    match names.resolve(&path).as_deref() {
        Some("itertools.count" | "itertools.cycle") => true,
        Some("itertools.repeat") => {
            matches!(call.arguments.as_slice(), [only] if !is_keyword(only) && !is_splat(only))
        }
        _ => false,
    }
}
