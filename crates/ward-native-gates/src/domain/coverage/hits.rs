//! What a coverage report says about the lines of each file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const PERCENT: u64 = 100;

/// Covered and executable counts. `problem` is set when the report was unusable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCoverage {
    pub covered: u64,
    pub executable: u64,
}

impl LineCoverage {
    /// The whole percent, rounded down; 0 when nothing is executable.
    pub fn percent(self) -> u64 {
        (self.covered * PERCENT).checked_div(self.executable).unwrap_or(0)
    }

    /// Whether the coverage is under `minimum` percent.
    pub fn below(self, minimum: u64) -> bool {
        self.covered * PERCENT < minimum * self.executable
    }
}

/// Coverable and covered lines of one file, with the branch counts per line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileLines {
    pub coverable: BTreeSet<u32>,
    pub covered: BTreeSet<u32>,
    pub branches: BTreeMap<u32, u32>,
    pub covered_branches: BTreeMap<u32, u32>,
}

impl FileLines {
    /// Lines in `covered` that are not coverable are dropped, as the record of 0.12.x does.
    pub fn new(coverable: BTreeSet<u32>, covered: BTreeSet<u32>, branches: BTreeMap<u32, u32>, covered_branches: BTreeMap<u32, u32>) -> FileLines {
        let covered = covered.intersection(&coverable).copied().collect();
        FileLines { coverable, covered, branches, covered_branches }
    }

    /// The union of both; branch counts take the larger value per line.
    pub fn merge(&self, other: &FileLines) -> FileLines {
        let larger = |first: &BTreeMap<u32, u32>, second: &BTreeMap<u32, u32>| {
            let mut merged = first.clone();
            for (line, count) in second {
                let entry = merged.entry(*line).or_insert(0);
                *entry = (*entry).max(*count);
            }
            merged
        };
        FileLines::new(
            self.coverable.union(&other.coverable).copied().collect(),
            self.covered.union(&other.covered).copied().collect(),
            larger(&self.branches, &other.branches),
            larger(&self.covered_branches, &other.covered_branches),
        )
    }

    pub fn branch_count(&self) -> u64 {
        self.branches.values().map(|count| u64::from(*count)).sum()
    }

    pub fn covered_branch_count(&self) -> u64 {
        self.covered_branches.values().map(|count| u64::from(*count)).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A file path (lcov).
    Path,
    /// A package directory and a file name (JaCoCo).
    PackageFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub name: String,
    pub lines: FileLines,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineHits {
    pub report: PathBuf,
    pub entries: Vec<Entry>,
    pub records_branches: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(coverable: &[u32], covered: &[u32], branches: &[(u32, u32)]) -> FileLines {
        FileLines::new(coverable.iter().copied().collect(), covered.iter().copied().collect(), branches.iter().copied().collect(), BTreeMap::new())
    }

    #[test]
    fn percent_rounds_down_and_below_compares_exactly() {
        let coverage = LineCoverage { covered: 2, executable: 3 };
        assert_eq!(coverage.percent(), 66);
        assert!(coverage.below(67) && !coverage.below(66));
        assert_eq!(LineCoverage { covered: 0, executable: 0 }.percent(), 0);
    }

    #[test]
    fn merging_unites_lines_and_keeps_the_larger_branch_count() {
        let merged = lines(&[1, 2], &[1, 9], &[(1, 2)]).merge(&lines(&[2, 3], &[2], &[(1, 4), (3, 1)]));
        assert_eq!(merged.coverable, [1, 2, 3].into());
        assert_eq!(merged.covered, [1, 2].into());
        assert_eq!(merged.branch_count(), 5);
        assert_eq!(merged.covered_branch_count(), 0);
    }
}
