//! The excuses of the rules that advise a method that only some receivers have.
use super::declared::{Typer, head, standard_collection};
use super::{Place, at_places, place};
use crate::domain::trees::{all, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The receiver two calls down: `value` of `value.as_str().len()` and `value.iter().count()`.
fn first_receiver(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let call = |one: &SyntaxNode| one.kind == "expression" && one.children.iter().nth(1).is_some_and(|dot| text(dot) == ".");
    let inner = node.children.first().filter(|_| call(node))?;
    inner.children.first().filter(|_| call(inner))
}

/// `value.iter().count()` where neither the source nor the type facts show that `value` has `len`.
pub fn iter_count(root: &SyntaxNode, matched: &BTreeSet<Place>, types: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let Some(receiver) = first_receiver(node) else { return };
        let sized = |ty: &str| standard_collection(ty) || head(ty) == "SetMatches";
        let by_facts = types.type_of(&receiver.span).is_some_and(|ty| {
            matches!(ty.name.as_str(), "[" | "slice" | "array") || sized(&ty.name)
        });
        if !by_facts && !typer.type_of(receiver, above).is_some_and(|ty| sized(&ty)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// `value.as_str().len()` where nothing shows that `value` is a `String`: the `as_str` of another type gives a text
/// that the value itself has no `len` or `as_bytes` for.
pub fn redundant_as_str(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let Some(receiver) = first_receiver(node) else { return };
        if !typer.type_of(receiver, above).is_some_and(|ty| head(&ty) == "String") {
            excused.insert(place(node));
        }
    });
    excused
}

/// The `Seek` of the `futures` crates has no `rewind`: a file that imports its `SeekFrom` or its extension trait
/// seeks through it.
pub fn seek_to_start(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let futures = all(root, "useDeclaration").into_iter().map(text).any(|one| {
        let path = one.trim_start_matches("use").trim_start_matches("::");
        path.starts_with("futures") && (path.contains("SeekFrom") || path.contains("AsyncSeekExt"))
    });
    if futures { matched.clone() } else { BTreeSet::new() }
}
