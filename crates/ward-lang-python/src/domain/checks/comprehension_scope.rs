//! Whether the parts of a loop would run, and give the same result, inside a comprehension. A
//! comprehension has a scope of its own, does not see the names of a class body and cannot read the
//! collection it is still building.
use super::helpers::{is_token, of_kinds, token_leaves, unwrap_any};
use super::loop_index::{FileIndex, Key};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{NameReference, ReferenceAccess, UnitScopes};
use ward_analysis_engine::domain::check::text;

/// Builtins that, called without arguments, read the scope of the caller, which inside a
/// comprehension is not the same one on every version.
const FRAME_BUILTINS: [&str; 4] = ["super", "locals", "vars", "dir"];

/// The parts of a loop that a comprehension would be made of.
pub(super) struct LoopParts<'a, 't> {
    /// The scope whose body holds the loop.
    pub(super) scope: usize,
    pub(super) loop_node: &'t SyntaxNode,
    pub(super) iterable: &'t SyntaxNode,
    /// The key, the value and the condition: what the comprehension evaluates in its own scope.
    pub(super) evaluated: Vec<&'t SyntaxNode>,
    /// The name of the collection the loop fills.
    pub(super) collection: &'a str,
    pub(super) variables: &'a [String],
}

/// Whether the parts mean the same inside a comprehension.
pub(super) fn fits_comprehension(index: &FileIndex<'_>, parts: &LoopParts<'_, '_>) -> bool {
    let scopes = index.names.scopes;
    let in_class = index.names.is_class(parts.scope);
    let collection_read = parts.evaluated.iter().chain([&parts.iterable]).any(|node| reads(scopes, node, parts.collection));
    !collection_read
        && !reaches_through_name(index, parts)
        && !parts.evaluated.iter().any(|node| holds_yield(node) || calls_frame_builtin(node))
        && walrus_fits(parts, in_class)
        && !(in_class && parts.evaluated.iter().any(|node| reads_class_name(index, parts, node)))
}

/// Whether the evaluated parts reach the collection through a function or lambda that reads it,
/// or an alias of it or of one of its members.
fn reaches_through_name(index: &FileIndex<'_>, parts: &LoopParts<'_, '_>) -> bool {
    let collection: Key = index.names.variable(parts.scope, parts.collection);
    parts.evaluated.iter().any(|node| references_in(index.names.scopes, node).any(|reference| index.reaches(reference.span.start_offset(), &collection)))
}

/// The references inside `node`; they are kept in source order.
fn references_in<'s>(scopes: &'s UnitScopes, node: &SyntaxNode) -> impl Iterator<Item = &'s NameReference> {
    let all = scopes.references();
    let (from, to) = (node.span.start_offset(), node.span.end_offset());
    let first = all.partition_point(|reference| reference.span.start_offset() < from);
    all[first..].iter().take_while(move |reference| reference.span.start_offset() < to)
}

/// Whether `node` reads `name`, in any scope inside it. Attribute and keyword names are no reads.
fn reads(scopes: &UnitScopes, node: &SyntaxNode, name: &str) -> bool {
    references_in(scopes, node).any(|reference| reference.access == ReferenceAccess::Read && reference.name == name)
}

/// Whether `node` reads, in the class body itself, a name the class body binds.
fn reads_class_name(index: &FileIndex<'_>, parts: &LoopParts<'_, '_>, node: &SyntaxNode) -> bool {
    references_in(index.names.scopes, node).filter(|reference| reference.scope == parts.scope && reference.access == ReferenceAccess::Read).any(|reference| {
        !parts.variables.contains(&reference.name) && index.names.binds(&(parts.scope, reference.name.clone()))
    })
}

fn holds_yield(node: &SyntaxNode) -> bool {
    token_leaves(node).any(|leaf| is_token(leaf, "yield"))
}

fn calls_frame_builtin(node: &SyntaxNode) -> bool {
    let calls = |call: &SyntaxNode| {
        let [callee, trailer, ..] = call.children.as_slice() else { return false };
        let name = unwrap_any(callee);
        let empty = trailer.children.len() == 2 && trailer.children.first().is_some_and(|open| is_token(open, "("));
        empty && FRAME_BUILTINS.contains(&text(name).as_str())
    };
    (node.kind == "atom_expr" && calls(node)) || of_kinds(node, &["atom_expr"]).iter().any(|visit| calls(visit.node))
}

/// A comprehension cannot hold a walrus in its iterable, none at all in a class body, and none that
/// binds one of its own variables. One that binds the collection reads another list.
fn walrus_fits(parts: &LoopParts<'_, '_>, in_class: bool) -> bool {
    if !walrus_targets(parts.iterable).is_empty() {
        return false;
    }
    let targets = walrus_targets(parts.loop_node);
    let binds_own = targets.iter().any(|name| name == parts.collection || parts.variables.contains(name));
    !binds_own && !(in_class && !targets.is_empty())
}

/// The names that the `:=` expressions in `node` bind.
fn walrus_targets(node: &SyntaxNode) -> Vec<String> {
    let visits = of_kinds(node, &["namedexpr_test"]);
    visits
        .iter()
        .map(|visit| visit.node)
        .chain((node.kind == "namedexpr_test").then_some(node))
        .filter(|walrus| walrus.children.get(1).is_some_and(|operator| is_token(operator, ":=")))
        .map(|walrus| text(&walrus.children[0]))
        .collect()
}
