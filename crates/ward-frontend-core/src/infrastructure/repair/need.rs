//! The places of a batch that a read file does not need: valid code that only looks like a form.
//! Each is undone alone on a parse of the edited tree; when the file is still read it stays undone,
//! so every edit left was kept at its own error or cannot be left out.
//!
//! A parse of the edited tree can still read much of the file, so a place is first tried in the
//! text around it: the file without the far statements and members. When that is read with the
//! place and not without it, the place is needed.

use super::attempt::Attempt;
use super::search::{Place, undoable};
use super::{Edit, Grammar};
use std::collections::HashMap;
use std::ops::Range;
use tree_sitter::{Node, Parser};

/// Takes the batched places that are not needed out of the read `attempt` and `places`. The places
/// that stay are no longer marked as batched. `original` is the text before any repair.
pub(super) fn prune<G: Grammar>(
    grammar: &G,
    parser: &mut Parser,
    tokens: &G::Tokens,
    original: &str,
    attempt: &mut Attempt,
    places: &mut Vec<Place>,
) -> Option<()> {
    if places.iter().all(|place| !place.batched) {
        return Some(());
    }
    let mut kept = attempt.clone();
    let mut unneeded = Vec::new();
    let mut alone = Alone::default();
    for index in 0..places.len() {
        if !places[index].batched {
            continue;
        }
        let edits = undoable(places, index, &unneeded);
        if edits.is_empty() || alone.needs(parser, &kept, &edits, original) {
            continue;
        }
        let mut trial = kept.clone();
        trial.edited.undo(&edits, original);
        if still_read(grammar, parser, tokens, &mut trial) {
            kept = trial;
            unneeded.push(index);
        }
    }
    places.iter_mut().for_each(|place| place.batched = false);
    if unneeded.is_empty() {
        return Some(());
    }
    // The tree of the result is that of a parse from nothing; when it fails, all places stay.
    let mut fresh = kept.reparsed(parser)?;
    fresh.judge(grammar, parser, tokens);
    if fresh.failure.is_none() {
        *attempt = fresh;
        let mut index = 0;
        places.retain(|_| {
            index += 1;
            !unneeded.contains(&(index - 1))
        });
    }
    Some(())
}

/// The children of a body on each side of the one with the place that stay with it: the sign
/// between two statements or members is a child too.
const NEIGHBOURS: usize = 2;

/// What is known of places tried alone, by their text with and without the place: a file with
/// many places of one form holds the same text many times.
#[derive(Default)]
struct Alone(HashMap<(String, String), bool>);

impl Alone {
    /// Whether the text around `edits` is read with them and not without them.
    fn needs(&mut self, parser: &mut Parser, attempt: &Attempt, edits: &[Edit], original: &str) -> bool {
        let Some(texts) = around(attempt, edits, original) else {
            return false;
        };
        let mut reads = |text: &str| parser.parse(text, None).is_some_and(|tree| !tree.root_node().has_error());
        *self.0.entry(texts).or_insert_with_key(|(written, undone)| reads(written) && !reads(undone))
    }
}

/// The text around `edits`, with and without them: the file without the statements and members
/// that are far from the place, so that the declarations that hold it stay, as they can be what
/// its form needs.
fn around(attempt: &Attempt, edits: &[Edit], original: &str) -> Option<(String, String)> {
    let start = edits.iter().map(|edit| edit.range.start).min()?;
    let end = edits.iter().map(|edit| edit.range.end).max()?;
    let root = attempt.tree.root_node();
    let mut kept = Vec::new();
    let mut from = 0;
    let mut node = Some(root);
    let mut far = Vec::new();
    while let Some(parent) = node {
        node = list_step(parent, start, end, &mut far);
    }
    far.sort_by_key(|range: &Range<usize>| range.start);
    for range in far {
        kept.push(from..range.start.max(from));
        from = from.max(range.end);
    }
    kept.push(from..original.len());
    attempt.edited.slice(&kept, edits, original)
}

/// The child of `parent` that holds the bytes `start..end`, if one does. When `parent` is the file
/// or a body in braces, the children that are far from that one are added to `far`.
fn list_step<'t>(parent: Node<'t>, start: usize, end: usize, far: &mut Vec<Range<usize>>) -> Option<Node<'t>> {
    // Children are found by index: a file holds thousands of them, and reading them all for each
    // place would take quadratic time.
    let count = usize::try_from(parent.child_count()).unwrap_or(usize::MAX);
    let found = parent.walk().goto_first_child_for_byte(start);
    let holds = found.and_then(|at| child(parent, at)).filter(|c| c.start_byte() <= start && end <= c.end_byte());
    let braced = child(parent, 0).is_some_and(|c| c.kind() == "{");
    if parent.parent().is_none() || braced {
        // The braces themselves stay.
        let inside = usize::from(braced)..count.saturating_sub(usize::from(braced));
        let after = found.unwrap_or(count);
        // One range before the neighbours and one after them.
        let before = inside.start..after.saturating_sub(NEIGHBOURS).clamp(inside.start, inside.end);
        let behind = (after + NEIGHBOURS + 1).clamp(inside.start, inside.end)..inside.end;
        for run in [before, behind] {
            if !run.is_empty()
                && let (Some(first), Some(last)) = (child(parent, run.start), child(parent, run.end - 1))
            {
                far.push(first.start_byte()..last.end_byte());
            }
        }
    }
    holds
}

/// The child `index` of `node`.
fn child(node: Node, index: usize) -> Option<Node> {
    u32::try_from(index).ok().and_then(|index| node.child(index))
}

/// Whether the edited text of `trial` is still read. A tree with no tolerated error is parsed only
/// up to its first error, which spares the recovery of a place that is needed.
fn still_read<G: Grammar>(grammar: &G, parser: &mut Parser, tokens: &G::Tokens, trial: &mut Attempt) -> bool {
    if trial.has_no_error() {
        return trial.parse_clean(parser);
    }
    if trial.parse_from_edited(parser).is_none() {
        return false;
    }
    trial.judge(grammar, parser, tokens);
    trial.failure.is_none()
}
