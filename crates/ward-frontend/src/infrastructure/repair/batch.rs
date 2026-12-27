//! The other places of a repair that was just kept. A file with many places of one form has the
//! same error at each, and a parse for each place would cost the square of their number. So the
//! places whose error has the shape of the repaired one are written together and judged by one
//! parse, which keeps them only when each of them takes its error away.

use super::attempt::Attempt;
use super::search::{Proposal, first_at};
use super::{Grammar, Repair, Tokens};
use tree_sitter::{Node, Parser, Tree};

/// The most leaves of an error that its shape keeps.
const SHAPE_LEAVES: usize = 32;

/// What an error looks like, whatever names and values it holds: the kind of the node around it,
/// its own kind and the kinds of its first leaves.
#[derive(PartialEq, Eq)]
struct Shape(Vec<u16>);

/// A repair kept at one place: the repair, the proposal and the failing attempt it repaired.
pub(super) struct Kept<'a, T> {
    pub(super) repair: &'a Repair<T>,
    pub(super) proposal: &'a Proposal,
    pub(super) before: &'a Attempt,
}

/// `after`, the attempt with the kept repair, with the same repair at every other error of the same
/// shape, and the places added; none when there is no such place or one of them does not help.
pub(super) fn others<G: Grammar>(
    grammar: &G,
    parser: &mut Parser,
    tokens: &G::Tokens,
    kept: &Kept<'_, G::Tokens>,
    after: &Attempt,
) -> Option<(Attempt, Vec<Proposal>)> {
    let failed = kept.before.failure?;
    let repaired = errors(&kept.before.tree).into_iter().find(|node| node.end_byte() >= failed.start)?;
    let shape = shape_of(repaired);
    // Where the form stands, counted in tokens from the start of its error.
    let form = kept.proposal.token;
    let start = first_at(tokens, repaired.start_byte());
    let remaining = errors(&after.tree);
    let places: Vec<Proposal> = remaining
        .iter()
        .filter(|node| shape_of(**node) == shape)
        .filter_map(|node| (first_at(tokens, node.start_byte()) + form).checked_sub(start))
        .filter(|&token| token < tokens.count())
        .map(|token| Proposal { name: kept.repair.name, token, edits: (kept.repair.edits)(tokens, token) })
        .filter(|place| !place.edits.iter().all(|edit| after.holds(edit)))
        .collect();
    if places.is_empty() {
        return None;
    }
    let edits: Vec<_> = places.iter().flat_map(|place| place.edits.clone()).collect();
    let mut all = after.with(parser, &edits)?;
    all.failure = grammar.failure(parser, &all.tree, tokens, &all.text);
    let further = all.failure.is_none_or(|failure| after.failure.is_some_and(|single| failure >= single));
    let fewer = errors(&all.tree).len() + places.len() <= remaining.len();
    (further && fewer).then_some((all, places))
}

/// The outermost `ERROR` and `MISSING` nodes of a tree, in source order.
fn errors(tree: &Tree) -> Vec<Node<'_>> {
    let mut cursor = tree.walk();
    let mut pending = vec![tree.root_node()];
    let mut found = Vec::new();
    while let Some(node) = pending.pop() {
        if node.is_error() || node.is_missing() {
            found.push(node);
        } else if node.has_error() {
            let first = pending.len();
            pending.extend(node.children(&mut cursor));
            pending[first..].reverse();
        }
    }
    found
}

fn shape_of(error: Node) -> Shape {
    let mut kinds = vec![error.parent().map_or(0, |parent| parent.kind_id()), error.kind_id()];
    let mut cursor = error.walk();
    let mut pending = vec![error];
    while let Some(node) = pending.pop() {
        if kinds.len() >= SHAPE_LEAVES {
            break;
        }
        if node.child_count() == 0 {
            kinds.push(node.kind_id());
        }
        let first = pending.len();
        pending.extend(node.children(&mut cursor));
        pending[first..].reverse();
    }
    Shape(kinds)
}
