//! Finds the token sequences that repeat across files, as PMD CPD and jscpd do. Windows of the
//! minimum length are hashed with a rolling polynomial hash and grouped by exact comparison, and
//! each group is reported once, at the place where its copies first differ before them, extended
//! to the longest run that all copies share. A run whose copies would overlap in one file is
//! shortened to the distance between them.

use super::tokens::{FileTokens, Token, compact};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::Span;

const BASE: u64 = 1_000_003;
const MIN_COPIES: usize = 2;

/// One place where a repeated sequence occurs: its file and the span of the whole copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// The file.
    pub path: String,
    /// The span of the whole copy.
    pub span: Span,
}

/// A token sequence of `length` tokens that occurs at two or more places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clone {
    /// The tokens of one copy.
    pub length: usize,
    /// The places, in path and source order.
    pub copies: Vec<Copy>,
}

/// The repeated sequences of at least `min_tokens` tokens among `files`, in path and source order.
///
/// # Panics
/// Panics when `min_tokens` is zero, which the rule options forbid.
#[must_use]
pub fn detect(files: &BTreeMap<String, Vec<Token>>, min_tokens: usize) -> Vec<Clone> {
    detect_files(&compact(files), min_tokens)
}

/// Like [`detect`], over the tokens of each file as ids.
///
/// # Panics
/// Panics when `min_tokens` is zero, which the rule options forbid.
#[must_use]
pub fn detect_files(files: &BTreeMap<String, FileTokens>, min_tokens: usize) -> Vec<Clone> {
    assert!(min_tokens >= 1, "min_tokens must be at least 1");
    let corpus = Corpus::new(files);
    let mut clones = Vec::new();
    for bucket in corpus.windows_by_hash(min_tokens) {
        for members in corpus.sequence_classes(&bucket, min_tokens) {
            if members.len() >= MIN_COPIES {
                clones.extend(corpus.clone_of(&members, min_tokens));
            }
        }
    }
    clones.sort_by_key(|clone| {
        let first = &clone.copies[0];
        (first.path.clone(), first.span.start_line(), first.span.start_column())
    });
    clones
}

fn power(length: usize) -> u64 {
    (0..length).fold(1_u64, |power, _| power.wrapping_mul(BASE))
}

/// The token ids of every file in one array, with the file of each position. The spans stay in the
/// files, which the corpus borrows.
struct Corpus<'a> {
    files: Vec<(&'a str, &'a FileTokens)>,
    ids: Vec<u32>,
    file_of: Vec<usize>,
    /// Where the tokens of each file begin in `ids`.
    starts: Vec<usize>,
}

impl<'a> Corpus<'a> {
    fn new(files: &'a BTreeMap<String, FileTokens>) -> Self {
        let mut corpus = Self {
            files: Vec::with_capacity(files.len()),
            ids: Vec::new(),
            file_of: Vec::new(),
            starts: Vec::with_capacity(files.len()),
        };
        for (index, (path, tokens)) in files.iter().enumerate() {
            corpus.files.push((path.as_str(), tokens));
            corpus.starts.push(corpus.ids.len());
            corpus.ids.extend_from_slice(&tokens.ids);
            corpus.file_of.resize(corpus.ids.len(), index);
        }
        corpus
    }

    /// The span of the token at `position`.
    fn span(&self, position: usize) -> Span {
        let file = self.file_of[position];
        self.files[file].1.spans[position - self.starts[file]]
    }

    /// The groups of two or more starts of windows of `length` tokens inside one file that share a
    /// hash, each in start order and the groups in the order of their first start.
    fn windows_by_hash(&self, length: usize) -> Vec<Vec<usize>> {
        let power = power(length);
        let mut prefix = Vec::with_capacity(self.ids.len() + 1);
        prefix.push(0_u64);
        let mut hash = 0_u64;
        for id in &self.ids {
            hash = hash.wrapping_mul(BASE).wrapping_add(u64::from(*id) + 1);
            prefix.push(hash);
        }
        let mut windows: Vec<(u64, usize)> = (0..self.ids.len())
            .filter(|start| self.fits(*start, length))
            .map(|start| (prefix[start + length].wrapping_sub(prefix[start].wrapping_mul(power)), start))
            .collect();
        drop(prefix);
        windows.sort_unstable();
        let mut groups: Vec<Vec<usize>> = windows
            .chunk_by(|left, right| left.0 == right.0)
            .filter(|group| group.len() >= MIN_COPIES)
            .map(|group| group.iter().map(|window| window.1).collect())
            .collect();
        groups.sort_unstable_by_key(|group| group[0]);
        groups
    }

    /// Splits the starts of one hash bucket into groups whose windows are equal token for token.
    fn sequence_classes(&self, bucket: &[usize], length: usize) -> Vec<Vec<usize>> {
        let mut classes: Vec<Vec<usize>> = Vec::new();
        for &start in bucket {
            match classes
                .iter_mut()
                .find(|group| self.same_window(group[0], start, length))
            {
                Some(group) => group.push(start),
                None => classes.push(vec![start]),
            }
        }
        classes
    }
}

/// Growing a class of equal windows into the clone it reports.
impl Corpus<'_> {
    /// The clone of the sequence at `members`, or nothing when the copies share their token before
    /// them, since that longer clone is reported where the copies first differ.
    fn clone_of(&self, members: &[usize], length: usize) -> Option<Clone> {
        if self.shares_predecessor(members) {
            return None;
        }
        let extended = self.cap_to_non_overlapping(members, self.extend(members, length));
        if extended < length {
            return None;
        }
        let copies = members
            .iter()
            .map(|&member| Copy {
                path: self.files[self.file_of[member]].0.to_owned(),
                span: span_between(self.span(member), self.span(member + extended - 1)),
            })
            .collect();
        Some(Clone {
            length: extended,
            copies,
        })
    }

    /// Whether every member has a token before it in its file, and all those tokens are equal.
    fn shares_predecessor(&self, members: &[usize]) -> bool {
        let first = members[0];
        if first == 0 || self.file_of[first - 1] != self.file_of[first] {
            return false;
        }
        members.iter().all(|&member| {
            member != 0
                && self.file_of[member - 1] == self.file_of[member]
                && self.ids[member - 1] == self.ids[first - 1]
        })
    }

    /// The longest length, from `length`, that every member's window shares.
    fn extend(&self, members: &[usize], length: usize) -> usize {
        let mut extended = length;
        while self.shares_token(members, extended) {
            extended += 1;
        }
        extended
    }

    /// Whether every member has a token at `offset` and all those tokens are equal.
    fn shares_token(&self, members: &[usize], offset: usize) -> bool {
        if !members.iter().all(|&member| self.fits(member, offset + 1)) {
            return false;
        }
        let expected = self.ids[members[0] + offset];
        members
            .iter()
            .all(|&member| self.ids[member + offset] == expected)
    }

    /// Shortens `extended` to the distance between neighbouring copies in one file, so that no two
    /// copies of the clone overlap.
    fn cap_to_non_overlapping(&self, members: &[usize], extended: usize) -> usize {
        members.windows(2).fold(extended, |capped, pair| {
            if self.file_of[pair[0]] == self.file_of[pair[1]] {
                capped.min(pair[1] - pair[0])
            } else {
                capped
            }
        })
    }

    fn same_window(&self, left: usize, right: usize, length: usize) -> bool {
        (0..length).all(|offset| self.ids[left + offset] == self.ids[right + offset])
    }

    /// Whether a window of `length` tokens starting at `start` stays in its file.
    fn fits(&self, start: usize, length: usize) -> bool {
        let file = self.file_of[start];
        start + length <= self.starts[file] + self.files[file].1.len()
    }
}

/// The span from the start of `first` to the end of `last`.
fn span_between(first: Span, last: Span) -> Span {
    Span::new(
        first.start_line(),
        first.start_column(),
        last.end_line(),
        last.end_column(),
        first.start_offset(),
        last.end_offset(),
    )
    .unwrap_or(first)
}
