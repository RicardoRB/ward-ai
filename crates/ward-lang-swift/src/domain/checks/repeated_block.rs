//! `swift-repeated-statement-block`: a run of statements pasted again and again in one file.
use super::trees::{descendants, token};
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

/// The variable a member chain starts at: `a` of `a.b?.c`.
fn chain_head(node: &SyntaxNode) -> Option<&str> {
    match node.kind.as_str() {
        "postfix_expression" => chain_head(node.children.first()?),
        "primary_expression" => {
            let name = token(descendants(node, "Identifier").first()?)?;
            let variable = node.children.first()?.kind == "declaration_identifier" && name.starts_with(char::is_lowercase);
            variable.then_some(name)
        }
        _ => None,
    }
}

/// The variables that `node` reads a member of, in the order of their first member, added to `names`.
fn receivers<'a>(node: &'a SyntaxNode, names: &mut Vec<&'a str>) {
    if let [object, dot, _] = node.children.as_slice()
        && dot.kind == "'.'"
        && let Some(name) = chain_head(object).filter(|name| !names.contains(name))
    {
        names.push(name);
    }
    node.children.iter().for_each(|part| receivers(part, names));
}

/// The place of a receiver in `names`, for a token that reads or declares it.
fn renamed(node: &SyntaxNode, above: [&str; 2], names: &[&str]) -> Option<usize> {
    let [grand, parent] = above;
    let named = parent == "declaration_identifier" && matches!(grand, "primary_expression" | "identifier_pattern");
    named.then(|| names.iter().position(|name| token(node) == Some(name)))?
}

/// Feeds the shape of `node` to the hasher: node kinds and the text of every token that is not a
/// literal, a receiver by its place in `names`. So two statements that differ only in their literals,
/// or in which variable takes the same calls, have the same shape.
fn shape(node: &SyntaxNode, in_literal: bool, above: [&str; 2], names: &[&str], hasher: &mut DefaultHasher) {
    node.kind.hash(hasher);
    if node.children.is_empty() {
        if let Some(place) = renamed(node, above, names) {
            place.hash(hasher);
        } else if !in_literal {
            node.fields.get("text").hash(hasher);
        }
        return;
    }
    let literal = in_literal || node.kind == "literal";
    let below = [above[1], node.kind.as_str()];
    node.children.iter().filter(|part| part.kind != "comment").for_each(|part| shape(part, literal, below, names, hasher));
    0_u8.hash(hasher);
}

/// The shape of a run of statements, their receivers named by first use.
fn run_shape(statements: &[&SyntaxNode]) -> u64 {
    let mut names = Vec::new();
    statements.iter().for_each(|statement| receivers(statement, &mut names));
    let mut hasher = DefaultHasher::new();
    statements.iter().for_each(|statement| shape(statement, false, ["", ""], &names, &mut hasher));
    hasher.finish()
}

/// The windows of `BLOCK_LENGTH` statements, grouped by shape, each group in source order. A window
/// of one statement shape four times is a sequence of like statements, not a pasted block.
fn windows(lists: &[Vec<&SyntaxNode>]) -> Vec<Vec<Place>> {
    let mut groups: HashMap<u64, Vec<Place>> = HashMap::new();
    let mut order: Vec<u64> = Vec::new();
    for (list_at, list) in lists.iter().enumerate() {
        let alone: Vec<u64> = list.iter().map(|statement| run_shape(std::slice::from_ref(statement))).collect();
        for (at, window) in list.windows(BLOCK_LENGTH).enumerate() {
            if alone[at..at + BLOCK_LENGTH].iter().all(|statement| *statement == alone[at]) {
                continue;
            }
            let key = run_shape(window);
            let places = groups.entry(key).or_insert_with(|| {
                order.push(key);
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
