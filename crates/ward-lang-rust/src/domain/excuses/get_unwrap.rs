//! `receiver.get(key).unwrap()` where the source does not show that `receiver[key]` exists: `get` is also a method
//! of many types that have no `Index`, such as the captures of a match, and a map has no `IndexMut`.
use super::declared::{Typer, head, referred};
use super::{Place, at_places, place};
use crate::domain::trees::{child, children, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

pub fn get_unwrap(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let Some((receiver, mutable, range)) = got(node) else { return };
        if !range && !typer.type_of(receiver, above).is_some_and(|ty| indexable(referred(&ty), mutable)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// The receiver of the `get` below an `unwrap`, whether it is `get_mut`, and whether its argument is a range,
/// which only a sequence takes.
fn got(node: &SyntaxNode) -> Option<(&SyntaxNode, bool, bool)> {
    if node.kind != "expression" {
        return None;
    }
    let get = node.children.first().filter(|one| one.kind == "expression")?;
    let [receiver, _, segment, ..] = get.children.as_slice() else { return None };
    let method = find(segment, "identifier").map(name)?;
    let range = child(get, "callParams").is_some_and(|all| {
        children(all, "expression").any(|one| one.children.iter().any(|part| matches!(text(part).as_str(), ".." | "..=")))
    });
    Some((receiver, method == "get_mut", range))
}

/// Whether `ty[key]` stands for `ty.get(key)`: a sequence has `Index` and `IndexMut`, a map only `Index`.
fn indexable(ty: &str, mutable: bool) -> bool {
    let head = head(ty);
    matches!(head, "[" | "Vec" | "VecDeque" | "IndexMap" | "str" | "String") || !mutable && matches!(head, "HashMap" | "BTreeMap")
}
