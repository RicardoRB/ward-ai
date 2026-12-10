//! Finds the token sequences that repeat across files, as PMD CPD and jscpd do. Windows of the
//! minimum length are hashed with a rolling polynomial hash and grouped by exact comparison, and
//! each group is reported once, at the place where its copies first differ before them, extended
//! to the longest run that all copies share. A run whose copies would overlap in one file is
//! shortened to the distance between them.

use super::tokens::Token;
use std::collections::{BTreeMap, HashMap};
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

/// The tokens of every file in one array, with the file and end of each position.
struct Corpus {
    paths: Vec<String>,
    ids: Vec<usize>,
    file_of: Vec<usize>,
    file_end: Vec<usize>,
    spans: Vec<Span>,
    prefix: Vec<u64>,
}

impl Corpus {
    fn new(files: &BTreeMap<String, Vec<Token>>) -> Self {
        let mut corpus = Self {
            paths: Vec::new(),
            ids: Vec::new(),
            file_of: Vec::new(),
            file_end: Vec::new(),
            spans: Vec::new(),
            prefix: vec![0],
        };
        let mut interned: HashMap<&str, usize> = HashMap::new();
        for (path, tokens) in files {
            corpus.paths.push(path.clone());
            for token in tokens {
                let next = interned.len();
                let id = *interned.entry(token.value.as_str()).or_insert(next);
                corpus.ids.push(id);
                corpus.spans.push(token.span);
                corpus.file_of.push(corpus.paths.len() - 1);
            }
            let end = corpus.ids.len();
            corpus.file_end.resize(end, end);
        }
        for position in 0..corpus.ids.len() {
            let hash = corpus.prefix[position]
                .wrapping_mul(BASE)
                .wrapping_add(corpus.ids[position] as u64 + 1);
            corpus.prefix.push(hash);
        }
        corpus
    }

    /// The starts of every window of `length` tokens inside one file, grouped by hash, in the
    /// order the groups first appear.
    fn windows_by_hash(&self, length: usize) -> Vec<Vec<usize>> {
        let power = power(length);
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut index: HashMap<u64, usize> = HashMap::new();
        for start in (0..self.ids.len()).filter(|start| self.fits(*start, length)) {
            let hash = self.prefix[start + length]
                .wrapping_sub(self.prefix[start].wrapping_mul(power));
            let slot = *index.entry(hash).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[slot].push(start);
        }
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
                path: self.paths[self.file_of[member]].clone(),
                span: span_between(self.spans[member], self.spans[member + extended - 1]),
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
        start + length <= self.file_end[start]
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
