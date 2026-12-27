//! The other places of a repair that was just kept. A file with many places of one form would take
//! one parse for each, and each parse reads the file, so the later tokens that look like the
//! repaired one are written together and judged by one parse.
//!
//! None of these places was shown to be needed: the search undoes one when the parse fails near it,
//! and `need` takes out of a read file those it can be read without.

use super::attempt::Attempt;
use super::search::{AHEAD, Place, first_at};
use super::{Grammar, Repair, Tokens};
use std::collections::HashSet;
use tree_sitter::Parser;

/// `after`, the attempt with `repair` kept at token `kept`, with the same repair at the later
/// tokens of the same sign, and those places; none when there is no such place or one of them
/// makes the file fail earlier than it did. A token of `undone` is left alone.
pub(super) fn others<G: Grammar>(
    grammar: &G,
    parser: &mut Parser,
    tokens: &G::Tokens,
    (repair, kept): (&Repair<G::Tokens>, usize),
    after: &Attempt,
    undone: &HashSet<usize>,
) -> Option<(Attempt, Vec<Place>)> {
    // A file that is read needs no other place.
    let failure = after.failure?;
    let sign = tokens.sign(kept);
    // The parser accepted what stands well before the failure.
    let from = first_at(tokens, failure.start).saturating_sub(AHEAD).max(kept + 1);
    let places: Vec<Place> = (from..tokens.count())
        .filter(|&token| !undone.contains(&token) && tokens.sign(token) == sign)
        .filter_map(|token| {
            let edits = (repair.edits)(tokens, token);
            let new = !edits.iter().all(|edit| after.edited.holds(edit));
            new.then_some(Place { name: repair.name, token, edits, batched: true })
        })
        .collect();
    if places.is_empty() {
        return None;
    }
    let edits: Vec<_> = places.iter().flat_map(|place| place.edits.clone()).collect();
    let mut all = after.with(parser, &edits)?;
    all.judge(grammar, parser, tokens);
    let not_earlier = all.failure.is_none_or(|next| next.start >= failure.start);
    not_earlier.then_some((all, places))
}
