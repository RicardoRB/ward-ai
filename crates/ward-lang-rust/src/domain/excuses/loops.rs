//! The excuses of the rules of loops: the loop does something that the shorter form cannot.
use super::declared::{Typer, standard_collection};
use super::{Place, at_places, place};
use crate::domain::trees::{all, child, children, leaves, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found.into_iter().map(text).collect()
}

/// `for x in value.iter()` of a type of its own, which need not implement `IntoIterator` for a reference.
pub fn explicit_iter_loop(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let iterable: BTreeSet<String> = all(root, "traitImpl")
        .into_iter()
        .filter(|one| child(one, "typePath").is_some_and(|path| text(path).contains("IntoIterator")))
        .filter_map(|one| child(one, "type_").map(|ty| super::declared::head(&text(ty)).to_owned()))
        .collect();
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let receiver = child(node, "expression").and_then(|source| source.children.first());
        let Some(receiver) = receiver.filter(|_| node.kind == "iteratorLoopExpression") else { return };
        let own = typer.type_of(receiver, above).is_some_and(|ty| {
            !standard_collection(&ty) && !iterable.contains(super::declared::head(&ty))
        });
        if own {
            excused.insert(place(node));
        }
    });
    excused
}

/// A counting loop that reads another index than its counter from the same collection: the items alone do not give
/// that one.
pub fn needless_range_loop(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, _| {
        let bound = child(node, "expression").and_then(|range| children(range, "expression").nth(1));
        let (Some(counter), Some(collection), Some(body)) = (
            child(node, "pattern").map(text),
            bound.and_then(|len| len.children.first()).map(text),
            child(node, "blockExpression"),
        ) else {
            return;
        };
        if reads_elsewhere(body, &collection, &counter) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether an index below `node` reads `collection` at an index computed from `counter`, or through `to_mut`.
fn reads_elsewhere(node: &SyntaxNode, collection: &str, counter: &str) -> bool {
    let here = match node.children.as_slice() {
        [base, open, index, close] if text(open) == "[" && text(close) == "]" => {
            let base = text(base);
            base == format!("{collection}.to_mut()")
                || base == collection && text(index) != counter && tokens(index).iter().any(|one| one == counter)
        }
        _ => false,
    };
    here || node.children.iter().any(|below| reads_elsewhere(below, collection, counter))
}

/// A `while` of a flag that a macro of the body assigns, such as an arm of `select!`.
pub fn while_immutable_condition(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, _| {
        let (Some(condition), Some(body)) = (child(node, "expression"), child(node, "blockExpression")) else { return };
        let condition = text(condition);
        if tokens(body).windows(2).any(|pair| pair[0] == condition && pair[1] == "=") {
            excused.insert(place(node));
        }
    });
    excused
}

/// A `while let` over an iterator that the function uses again after the loop, which a `for` loop would consume.
pub fn while_let_on_iterator(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        if node.kind != "predicateLoopExpression" {
            return;
        }
        let next = child(node, "expression").and_then(|test| children(test, "expression").last());
        let iterator = next.and_then(|call| call.children.first());
        let function = above.iter().rev().find(|one| one.kind == "function_");
        let (Some(iterator), Some(function)) = (iterator, function) else { return };
        let used: Vec<&SyntaxNode> = {
            let mut found = Vec::new();
            leaves(function, &mut found);
            let after = found.partition_point(|leaf| leaf.span.start_offset() < node.span.end_offset());
            found.split_off(after)
        };
        let wanted = tokens(iterator);
        let after: Vec<String> = used.into_iter().map(text).collect();
        if !wanted.is_empty() && after.windows(wanted.len()).any(|window| window == wanted) {
            excused.insert(place(node));
        }
    });
    excused
}
