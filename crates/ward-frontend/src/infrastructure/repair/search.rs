//! The loop: try the repairs nearest to the failure, keep one that moves the failure later, and
//! start again from there. A place that a batch wrote near the failure is taken back first when
//! that moves it later.

use super::attempt::Attempt;
use super::{Applied, Edit, Failure, Grammar, Repair, Repaired, Tokens, batch, need};
use std::collections::HashSet;
use tree_sitter::Parser;

/// The tokens before the first error that can belong to the form it stands in, such as a long
/// attribute.
const BEHIND: usize = 256;

/// The tokens after the first error that can belong to the form it stands in.
pub(super) const AHEAD: usize = 16;

/// The most bytes of an error whose places are all its own.
const SHORT_ERROR: usize = 64;

/// The tokens before and after a failure whose batched places are tried first.
const CLOSE_BEHIND: usize = 16;
const CLOSE_AHEAD: usize = 4;

/// The most repairs that fail to help one failure before the file is left as it is.
const FAILED_PER_ROUND: usize = 6;

/// The most repairs that fail in one file, on top of one for each repair that was kept, so that a
/// file with many forms is read and a broken one is given up soon.
const FAILED_PER_FILE: usize = 48;

/// One repair at one token.
pub(super) struct Place {
    pub(super) name: &'static str,
    pub(super) token: usize,
    pub(super) edits: Vec<Edit>,
    /// Whether it was written with others and not shown to be needed yet.
    pub(super) batched: bool,
}

/// What the loop has done so far.
#[derive(Default)]
struct Progress {
    places: Vec<Place>,
    /// The tokens of the batched places that were taken back, which no batch writes again.
    undone: HashSet<usize>,
    failed: usize,
}

/// What one step of the loop gives.
enum Step<T> {
    /// What moves the failure later.
    To(T),
    /// Nothing does.
    Stuck,
}

/// An attempt with a repair that helped, the repair and its place.
type Found<'r, T> = (Attempt, &'r Repair<T>, Place);

/// What the loop works with for one file.
struct Search<'a, G: Grammar> {
    grammar: &'a G,
    repairs: &'a [Repair<G::Tokens>],
    tokens: &'a G::Tokens,
    /// The text before any repair.
    original: String,
}

/// Repairs the failing `attempt` as far as the repairs go.
pub(super) fn run<G: Grammar>(
    grammar: &G,
    repairs: &[Repair<G::Tokens>],
    parser: &mut Parser,
    tokens: &G::Tokens,
    mut attempt: Attempt,
) -> Option<Repaired> {
    let search = Search { grammar, repairs, tokens, original: attempt.edited.text.clone() };
    let mut progress = Progress::default();
    // Whether the tree of `attempt` came from a parse of an edited tree.
    let mut reused = false;
    loop {
        while let Step::To(next) = search.step(parser, &attempt, &mut progress)? {
            attempt = next;
            reused = true;
        }
        if reused {
            // The tree of the result must be that of a parse from nothing; when it fails
            // elsewhere, the loop goes on from it.
            attempt = attempt.reparsed(parser)?;
            attempt.judge(grammar, parser, tokens);
            reused = false;
            continue;
        }
        if attempt.failure.is_none() {
            need::prune(grammar, parser, tokens, &search.original, &mut attempt, &mut progress.places)?;
        }
        break;
    }
    log::debug!(
        "event=parse_text_repaired language={} repairs={} failed_attempts={} parsed={}",
        grammar.name(),
        progress.places.len(),
        progress.failed,
        attempt.failure.is_none()
    );
    let applied = progress.places.into_iter().map(|place| Applied { name: place.name, edits: place.edits }).collect();
    Some(attempt.into_repaired(applied))
}

impl<G: Grammar> Search<'_, G> {
    /// The next attempt: a batched place near the failure taken back, or a repair near it with its
    /// batch. None when the parser gives no tree.
    fn step(&self, parser: &mut Parser, attempt: &Attempt, progress: &mut Progress) -> Option<Step<Attempt>> {
        let Some(failure) = attempt.failure else {
            return Some(Step::Stuck);
        };
        // A place next to the failure can be what breaks it, so it is taken back before any repair
        // is tried. Those further away are judged only when no repair helps: most are needed, and
        // each try costs a parse.
        let start = first_at(self.tokens, failure.start);
        let close = (start.saturating_sub(CLOSE_BEHIND), start + CLOSE_AHEAD);
        if let Step::To(next) = self.take_back(parser, attempt, failure, close, progress)? {
            return Some(Step::To(next));
        }
        let Step::To((next, repair, place)) = self.advance(parser, attempt, failure, progress)? else {
            return self.take_back(parser, attempt, failure, window(self.tokens, failure), progress);
        };
        let kept = (repair, place.token);
        progress.places.push(place);
        let batch = batch::others(self.grammar, parser, self.tokens, kept, &next, &progress.undone);
        let Some((all, places)) = batch else {
            return Some(Step::To(next));
        };
        progress.places.extend(places);
        Some(Step::To(all))
    }

    /// The attempt without one of the batched places of the tokens `from..to`, when that moves the failure later or
    /// leaves a short error where it is.
    fn take_back(
        &self,
        parser: &mut Parser,
        attempt: &Attempt,
        failure: Failure,
        (from, to): (usize, usize),
        progress: &mut Progress,
    ) -> Option<Step<Attempt>> {
        let start = first_at(self.tokens, failure.start);
        let mut near: Vec<usize> = (0..progress.places.len())
            .filter(|&i| progress.places[i].batched && (from..to).contains(&progress.places[i].token))
            .collect();
        near.sort_by_key(|&i| progress.places[i].token.abs_diff(start));
        for index in near.into_iter().take(FAILED_PER_ROUND) {
            let edits = undoable(&progress.places, index, &[]);
            if edits.is_empty() {
                continue;
            }
            let mut next = attempt.without(parser, &edits, &self.original)?;
            next.judge(self.grammar, parser, self.tokens);
            // A place written over the error that leaves it where it is does nothing for it.
            let idle = over(&edits, failure) && next.failure.is_some_and(|after| after.start == failure.start);
            if idle || helps(&edits, failure, next.failure) {
                let place = progress.places.remove(index);
                progress.undone.insert(place.token);
                return Some(Step::To(next));
            }
        }
        Some(Step::Stuck)
    }

    /// The attempt with the first repair near `failure` that moves it later.
    fn advance(
        &self,
        parser: &mut Parser,
        attempt: &Attempt,
        failure: Failure,
        progress: &mut Progress,
    ) -> Option<Step<Found<'_, G::Tokens>>> {
        let mut failed_here = 0;
        for index in nearest(self.tokens, failure) {
            for repair in self.repairs {
                let edits = (repair.edits)(self.tokens, index);
                if edits.iter().all(|edit| attempt.edited.holds(edit)) {
                    continue;
                }
                if failed_here == FAILED_PER_ROUND || progress.failed >= FAILED_PER_FILE + progress.places.len() {
                    return Some(Step::Stuck);
                }
                let mut next = attempt.with(parser, &edits)?;
                next.judge(self.grammar, parser, self.tokens);
                if helps(&edits, failure, next.failure) {
                    let place = Place { name: repair.name, token: index, edits, batched: false };
                    return Some(Step::To((next, repair, place)));
                }
                failed_here += 1;
                progress.failed += 1;
            }
        }
        Some(Step::Stuck)
    }
}

/// The edits of the place at `index` that can be taken back: those that no other place holds. None
/// at all when another place overwrites some of the same bytes. The places of `gone` are ignored.
pub(super) fn undoable(places: &[Place], index: usize, gone: &[usize]) -> Vec<Edit> {
    let others = || {
        places.iter().enumerate().filter(|(i, _)| *i != index && !gone.contains(i)).flat_map(|(_, place)| &place.edits)
    };
    let mut free = Vec::new();
    for edit in &places[index].edits {
        if others().any(|other| other == edit) {
            continue;
        }
        if others().any(|other| other.range.start < edit.range.end && edit.range.start < other.range.end) {
            return Vec::new();
        }
        free.push(edit.clone());
    }
    free
}

/// Whether `edits` write over the error of `failure`, when it is short enough to say so: an error
/// node can hold the whole file.
fn over(edits: &[Edit], failure: Failure) -> bool {
    failure.end - failure.start <= SHORT_ERROR
        && edits.iter().any(|edit| edit.range.start < failure.end && edit.range.end > failure.start)
}

/// Whether `edits` leave the file read, or its first error further on. Edits that all stand before
/// the first error must move its start: one that only makes the error longer, or moves the
/// rejected token, has changed how the parser recovers from a mistake that is still there.
fn helps(edits: &[Edit], before: Failure, after: Option<Failure>) -> bool {
    after.is_none_or(|after| {
        let reaches = edits.iter().any(|edit| edit.range.end > before.start);
        after > before && (reaches || after.start > before.start)
    })
}

/// The first token and the token after the last one of those that can belong to the form of
/// `failure`.
fn window<T: Tokens>(tokens: &T, failure: Failure) -> (usize, usize) {
    let start = first_at(tokens, failure.start);
    let rejected = first_at(tokens, failure.rejected);
    let from = start.min(rejected).saturating_sub(BEHIND);
    (from, tokens.count().min(first_at(tokens, failure.end).max(rejected).saturating_add(AHEAD)))
}

/// The indexes of the tokens around `failure`, nearest first to the rejected token or to the start
/// of the first error, on both sides of each.
fn nearest<T: Tokens>(tokens: &T, failure: Failure) -> impl Iterator<Item = usize> {
    let start = first_at(tokens, failure.start);
    let rejected = first_at(tokens, failure.rejected);
    let (from, to) = window(tokens, failure);
    let distance = move |index: usize| index.abs_diff(start).min(index.abs_diff(rejected));
    (0..=to.saturating_sub(from)).flat_map(move |d| {
        let mut ring = [rejected.checked_sub(d), rejected.checked_add(d), start.checked_sub(d), start.checked_add(d)];
        for i in 1..ring.len() {
            if ring[..i].contains(&ring[i]) {
                ring[i] = None;
            }
        }
        ring.into_iter()
            .flatten()
            .filter(move |&index| (from..to).contains(&index) && distance(index) == d)
    })
}

/// The index of the first token that starts at `byte` or after it.
pub(super) fn first_at<T: Tokens>(tokens: &T, byte: usize) -> usize {
    let (mut low, mut high) = (0, tokens.count());
    while low < high {
        let middle = low + (high - low) / 2;
        if tokens.start(middle) < byte {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}
