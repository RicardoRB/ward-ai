//! `swift-repeated-statement-block`: a run of statements pasted again and again in one file.
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The statements a pasted block has at least.
const BLOCK_LENGTH: usize = 4;
/// How many times a block must occur in the file, the first copy included.
const COPIES: usize = 3;

/// Where a window of statements starts: the statement list and the index in it.
type Place = (usize, usize);

/// The `statement` nodes of a `statements` node, in order: the grammar nests each statement's
/// successors below it.
fn flatten<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.push(part),
            "statements_impl" => flatten(part, found),
            _ => {}
        }
    }
}

/// Every statement list of the tree: a block body, a case body, a closure body or the file.
fn statement_lists<'a>(node: &'a SyntaxNode, lists: &mut Vec<Vec<&'a SyntaxNode>>) {
    if node.kind == "statements" {
        let mut statements = Vec::new();
        flatten(node, &mut statements);
        lists.push(statements);
    }
    node.children.iter().for_each(|part| statement_lists(part, lists));
}

/// Feeds the shape of `node` to the hasher: node kinds and the text of every token that is not a
/// literal, so two statements that differ only in their literals have the same shape.
fn shape(node: &SyntaxNode, in_literal: bool, hasher: &mut DefaultHasher) {
    node.kind.hash(hasher);
    if node.children.is_empty() {
        if !in_literal {
            node.fields.get("text").hash(hasher);
        }
        return;
    }
    let literal = in_literal || node.kind == "literal";
    node.children.iter().filter(|part| part.kind != "comment").for_each(|part| shape(part, literal, hasher));
    0_u8.hash(hasher);
}

fn statement_shape(statement: &SyntaxNode) -> u64 {
    let mut hasher = DefaultHasher::new();
    shape(statement, false, &mut hasher);
    hasher.finish()
}

/// The windows of `BLOCK_LENGTH` statements, grouped by shape, each group in source order. A window
/// of one statement shape four times is a sequence of like statements, not a pasted block.
fn windows(lists: &[Vec<&SyntaxNode>]) -> Vec<Vec<Place>> {
    let mut groups: HashMap<Vec<u64>, Vec<Place>> = HashMap::new();
    let mut order: Vec<Vec<u64>> = Vec::new();
    for (list_at, list) in lists.iter().enumerate() {
        let shapes: Vec<u64> = list.iter().map(|statement| statement_shape(statement)).collect();
        for (at, window) in shapes.windows(BLOCK_LENGTH).enumerate() {
            if window.iter().all(|statement| *statement == window[0]) {
                continue;
            }
            let places = groups.entry(window.to_vec()).or_insert_with(|| {
                order.push(window.to_vec());
                Vec::new()
            });
            places.push((list_at, at));
        }
    }
    order.iter().filter_map(|key| groups.remove(key)).collect()
}

/// The copies of one group that do not overlap an earlier copy.
fn separate(places: Vec<Place>) -> Vec<Place> {
    let mut kept: Vec<Place> = Vec::new();
    for place in places {
        if kept.last().is_none_or(|last| last.0 != place.0 || place.1 >= last.1 + BLOCK_LENGTH) {
            kept.push(place);
        }
    }
    kept
}

/// For each window that repeats an earlier one: the place of the first copy.
fn later_copies(lists: &[Vec<&SyntaxNode>]) -> HashMap<Place, Place> {
    let mut copies = HashMap::new();
    for group in windows(lists) {
        let kept = separate(group);
        if kept.len() < COPIES {
            continue;
        }
        for place in &kept[1..] {
            copies.insert(*place, kept[0]);
        }
    }
    copies
}

/// `swift-repeated-statement-block`: the start of each later copy of a run of four statements or
/// more that the file holds three times. Windows that continue the copy before them are one
/// report.
#[must_use]
pub fn repeated_statement_block(root: &SyntaxNode) -> Vec<Span> {
    let mut lists = Vec::new();
    statement_lists(root, &mut lists);
    let copies = later_copies(&lists);
    let mut starts: Vec<Place> = copies
        .iter()
        .filter(|(place, first)| {
            let continues = place.1.checked_sub(1).and_then(|before| copies.get(&(place.0, before)));
            continues.is_none_or(|earlier| earlier.0 != first.0 || earlier.1 + 1 != first.1)
        })
        .map(|(place, _)| *place)
        .collect();
    starts.sort_unstable();
    starts.into_iter().map(|(list, at)| lists[list][at].span).collect()
}
