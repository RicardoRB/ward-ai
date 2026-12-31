//! The excuses of the rules of loops: the loop does something that the shorter form cannot.
use super::declared::{Typer, standard_collection};
use super::{Place, at_places, place};
use crate::domain::trees::{all, child, children, leaves, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found.into_iter().map(text).collect()
}

/// `for x in value.iter()` of a type of its own, which need not implement `IntoIterator` for a reference.
pub fn explicit_iter_loop(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut typer = Typer::of(root);
    let iterable: BTreeSet<String> = all(root, "traitImpl")
        .into_iter()
        .filter(|one| child(one, "typePath").is_some_and(|path| text(path).contains("IntoIterator")))
        .filter_map(|one| child(one, "type_").map(|ty| super::declared::head(&super::declared::type_text(ty)).to_owned()))
        .collect();
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let receiver = child(node, "expression").and_then(|source| source.children.first());
        let Some(receiver) = receiver.filter(|_| node.kind == "iteratorLoopExpression") else { return };
        let own = typer.type_of(receiver, above).is_some_and(|ty| {
            !standard_collection(&ty) && !channel(&ty, root) && !iterable.contains(super::declared::head(&ty))
        });
        if own {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether the type is the `Receiver` of `std::sync::mpsc`, a reference to which can be iterated.
fn channel(ty: &str, root: &SyntaxNode) -> bool {
    super::declared::head(ty) == "Receiver"
        && (ty.contains("mpsc::") || all(root, "useDeclaration").into_iter().any(|one| text(one).contains("std::sync::mpsc")))
}

/// A counting loop that reads another index than its counter from the same collection: the items alone do not give
/// that one.
pub fn needless_range_loop(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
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
pub fn while_immutable_condition(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, _| {
        let (Some(condition), Some(body)) = (child(node, "expression"), child(node, "blockExpression")) else { return };
        let condition = text(condition);
        if assigns(&tokens(body), &condition) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether the tokens assign `flag`; a `let` of the name makes another variable.
fn assigns(body: &[String], flag: &str) -> bool {
    body.iter().enumerate().any(|(at, token)| {
        let before = at.checked_sub(1).map_or("", |i| body[i].as_str());
        token == flag && body.get(at + 1).is_some_and(|next| next == "=") && !matches!(before, "let" | "mut")
    })
}

/// A `while let` over an iterator that the function uses again after the loop, which a `for` loop would consume.
pub fn while_let_on_iterator(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut read = HashMap::new();
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        if node.kind != "predicateLoopExpression" {
            return;
        }
        let next = child(node, "expression").and_then(|test| children(test, "expression").last());
        let iterator = next.and_then(|call| call.children.first());
        let function = above.iter().rev().find(|one| one.kind == "function_");
        let (Some(iterator), Some(function)) = (iterator, function) else { return };
        let all = read.entry(place(function)).or_insert_with(|| placed_tokens(function));
        let after = all.partition_point(|(at, _)| *at < node.span.end_offset());
        if used_again(&all[after..], &tokens(iterator)) {
            excused.insert(place(node));
        }
    });
    excused
}

fn placed_tokens(node: &SyntaxNode) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found.into_iter().map(|leaf| (leaf.span.start_offset(), text(leaf))).collect()
}

/// Whether `rest` reads the tokens of `wanted` again: not as the name of a member, and before a `let` binds the
/// name anew without reading it.
fn used_again(rest: &[(usize, String)], wanted: &[String]) -> bool {
    let token = |at: usize| rest.get(at).map_or("", |(_, one)| one.as_str());
    let reads = |at: usize| (0..wanted.len()).all(|ahead| token(at + ahead) == wanted[ahead]);
    let mut bound_anew = false;
    for at in 0..rest.len() {
        let before = at.checked_sub(1).map_or("", |i| token(i));
        if reads(at) && before != "." {
            if matches!(before, "let" | "mut") {
                bound_anew = true;
            } else {
                return true;
            }
        }
        if bound_anew && token(at) == ";" {
            return false;
        }
    }
    false
}
