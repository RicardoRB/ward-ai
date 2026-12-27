//! The loop: try the repairs nearest to the failure, keep one that moves the failure later, and
//! start again from there.

use super::attempt::Attempt;
use super::batch::{self, Kept};
use super::{Applied, Edit, Failure, Grammar, Repair, Repaired, Tokens};
use tree_sitter::Parser;

/// The tokens before the first error that can belong to the form it stands in, such as a long
/// attribute.
const BEHIND: usize = 256;

/// The tokens after the first error that can belong to the form it stands in.
const AHEAD: usize = 16;

/// The most repairs that fail to help one failure before the file is left as it is.
const FAILED_PER_ROUND: usize = 6;

/// The most repairs that fail in one file, on top of one for each repair that was kept, so that a
/// file with many forms is read and a broken one is given up soon.
const FAILED_PER_FILE: usize = 48;

/// One repair at one token.
pub(super) struct Proposal {
    pub(super) name: &'static str,
    pub(super) token: usize,
    pub(super) edits: Vec<Edit>,
}

/// What the loop has done so far.
#[derive(Default)]
struct Progress {
    applied: Vec<Applied>,
    failed: usize,
}

impl Progress {
    fn keep(&mut self, proposals: impl Iterator<Item = Proposal>) {
        self.applied.extend(proposals.map(|proposal| Applied { name: proposal.name, edits: proposal.edits }));
    }
}

/// Repairs the failing `attempt` as far as the repairs go.
pub(super) fn run<G: Grammar>(
    grammar: &G,
    repairs: &[Repair<G::Tokens>],
    parser: &mut Parser,
    tokens: &G::Tokens,
    mut attempt: Attempt,
) -> Option<Repaired> {
    let mut progress = Progress::default();
    // Whether the tree of `attempt` came from a parse of an edited tree.
    let mut reused = false;
    loop {
        while let Some((next, repair, proposal)) = advance(grammar, repairs, parser, tokens, &attempt, &mut progress) {
            let kept = Kept { repair, proposal: &proposal, before: &attempt };
            let (next, places) = match batch::others(grammar, parser, tokens, &kept, &next) {
                Some((all, places)) => (all, places),
                None => (next, Vec::new()),
            };
            progress.keep(std::iter::once(proposal).chain(places));
            attempt = next;
            reused = true;
        }
        if !reused {
            break;
        }
        // The tree of the result must be that of a parse from nothing; when it fails elsewhere,
        // the loop goes on from it.
        attempt = attempt.reparsed(parser)?;
        attempt.failure = grammar.failure(parser, &attempt.tree, tokens, &attempt.text);
        reused = false;
    }
    log::debug!(
        "event=parse_text_repaired language={} repairs={} failed_attempts={} parsed={}",
        grammar.name(),
        progress.applied.len(),
        progress.failed,
        attempt.failure.is_none()
    );
    Some(attempt.into_repaired(progress.applied))
}

/// The attempt with the first repair near the failure of `attempt` that moves it later.
fn advance<'r, G: Grammar>(
    grammar: &G,
    repairs: &'r [Repair<G::Tokens>],
    parser: &mut Parser,
    tokens: &G::Tokens,
    attempt: &Attempt,
    progress: &mut Progress,
) -> Option<(Attempt, &'r Repair<G::Tokens>, Proposal)> {
    let failure = attempt.failure?;
    let mut failed_here = 0;
    for index in nearest(tokens, failure) {
        for repair in repairs {
            let edits = (repair.edits)(tokens, index);
            if edits.iter().all(|edit| attempt.holds(edit)) {
                continue;
            }
            if failed_here == FAILED_PER_ROUND || progress.failed >= FAILED_PER_FILE + progress.applied.len() {
                return None;
            }
            let mut next = attempt.with(parser, &edits)?;
            next.failure = grammar.failure(parser, &next.tree, tokens, &next.text);
            if helps(&edits, failure, next.failure) {
                return Some((next, repair, Proposal { name: repair.name, token: index, edits }));
            }
            failed_here += 1;
            progress.failed += 1;
        }
    }
    None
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

/// The indexes of the tokens around `failure`, nearest first to the rejected token or to the start
/// of the first error, on both sides of each.
fn nearest<T: Tokens>(tokens: &T, failure: Failure) -> impl Iterator<Item = usize> {
    let start = first_at(tokens, failure.start);
    let rejected = first_at(tokens, failure.rejected);
    let from = start.min(rejected).saturating_sub(BEHIND);
    let to = tokens.count().min(first_at(tokens, failure.end).max(rejected).saturating_add(AHEAD));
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
