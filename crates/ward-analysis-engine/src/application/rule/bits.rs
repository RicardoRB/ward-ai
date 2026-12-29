//! The bit set of file numbers that the closures of the related files are made of.

/// A set of file numbers.
#[derive(Clone)]
pub(super) struct Bits(pub(super) Vec<u64>);

impl Bits {
    pub(super) fn new(len: usize) -> Self {
        Self(vec![0; len.div_ceil(64)])
    }

    /// Adds `file`; whether it was missing.
    pub(super) fn insert(&mut self, file: u32) -> bool {
        let (word, bit) = (file as usize / 64, 1_u64 << (file % 64));
        let missing = self.0[word] & bit == 0;
        self.0[word] |= bit;
        missing
    }

    pub(super) fn remove(&mut self, file: u32) {
        self.0[file as usize / 64] &= !(1_u64 << (file % 64));
    }

    pub(super) fn union(&mut self, other: &Self) {
        self.0.iter_mut().zip(&other.0).for_each(|(word, more)| *word |= more);
    }

    pub(super) fn remove_all(&mut self, other: &Self) {
        self.0.iter_mut().zip(&other.0).for_each(|(word, less)| *word &= !less);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.iter().all(|word| *word == 0)
    }

    /// The files in the set, ascending.
    pub(super) fn ids(&self) -> Vec<u32> {
        let mut found = Vec::new();
        for (index, word) in self.0.iter().enumerate() {
            let mut rest = *word;
            while rest != 0 {
                found.push(index as u32 * 64 + rest.trailing_zeros());
                rest &= rest - 1;
            }
        }
        found
    }
}
