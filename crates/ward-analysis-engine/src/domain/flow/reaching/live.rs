//! The set of writes that are live at one point of a graph, one bit for each write slot.

use std::ops::Range;
use std::sync::Arc;

const WORD: usize = 64;
const WORDS: usize = 8;
const CHUNK: usize = WORD * WORDS;

type Chunk = [u64; WORDS];

/// A large method has thousands of writes and blocks, and each block holds two of these sets. The
/// bits are in chunks that the sets share until one of them changes a chunk, so a block costs a
/// pointer for each chunk and the chunks that its own writes change.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Live(Vec<Arc<Chunk>>);

impl Live {
    /// The empty set over `slots` writes.
    pub(super) fn of(slots: usize) -> Self {
        let empty = Arc::new([0; WORDS]);
        Self(std::iter::repeat_with(|| Arc::clone(&empty)).take(slots.div_ceil(CHUNK)).collect())
    }

    pub(super) fn add(&mut self, slot: usize) {
        let (chunk, word, bit) = (slot / CHUNK, slot % CHUNK / WORD, 1 << (slot % WORD));
        if self.0[chunk][word] & bit == 0 {
            Arc::make_mut(&mut self.0[chunk])[word] |= bit;
        }
    }

    pub(super) fn add_all(&mut self, other: &Self) {
        for (own, more) in self.0.iter_mut().zip(&other.0) {
            if Arc::ptr_eq(own, more) || includes(own, more) {
                continue;
            }
            if includes(more, own) {
                *own = Arc::clone(more);
            } else {
                for (word, added) in Arc::make_mut(own).iter_mut().zip(more.iter()) {
                    *word |= added;
                }
            }
        }
    }

    /// Takes every write of the slots in `range` out of the set.
    pub(super) fn clear(&mut self, range: &Range<usize>) {
        for slot_word in range.start / WORD..range.end.div_ceil(WORD) {
            let mask = mask_of(slot_word, range);
            let (chunk, word) = (slot_word / WORDS, slot_word % WORDS);
            if self.0[chunk][word] & mask != 0 {
                Arc::make_mut(&mut self.0[chunk])[word] &= !mask;
            }
        }
    }

    /// The bits of the slots in `range`, the first of them at bit 0, with no empty word at the end.
    pub(super) fn extract(&self, range: &Range<usize>) -> Vec<u64> {
        let shift = range.start % WORD;
        let first = range.start / WORD;
        let mut words: Vec<u64> = (0..range.len().div_ceil(WORD))
            .map(|at| {
                let low = self.word(first + at) >> shift;
                let high = if shift == 0 { 0 } else { self.word(first + at + 1) << (WORD - shift) };
                low | high
            })
            .collect();
        clip(&mut words, range.len());
        words
    }

    fn word(&self, number: usize) -> u64 {
        self.0.get(number / WORDS).map_or(0, |chunk| chunk[number % WORDS])
    }

    /// The addresses of the chunks, so that a test can count the chunks that sets do not share.
    #[cfg(test)]
    pub(super) fn chunks(&self) -> impl Iterator<Item = *const Chunk> + '_ {
        self.0.iter().map(Arc::as_ptr)
    }
}

/// Whether `set` holds every write of `other`.
fn includes(set: &Chunk, other: &Chunk) -> bool {
    set.iter().zip(other).all(|(own, more)| more & !own == 0)
}

/// The bits of the word `number` that are slots of `range`.
fn mask_of(number: usize, range: &Range<usize>) -> u64 {
    let start = range.start.saturating_sub(number * WORD);
    let end = (range.end - number * WORD).min(WORD);
    u64::MAX << start & u64::MAX >> (WORD - end)
}

/// Drops the bits from `length` on and the empty words at the end.
fn clip(words: &mut Vec<u64>, length: usize) {
    if let Some(last) = words.last_mut().filter(|_| !length.is_multiple_of(WORD)) {
        *last &= u64::MAX >> (WORD - length % WORD);
    }
    while words.last() == Some(&0) {
        words.pop();
    }
}
