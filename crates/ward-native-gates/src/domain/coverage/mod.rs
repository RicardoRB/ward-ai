//! Line and branch coverage read from reports, and how a report's file names match source files.

mod hits;
mod matching;
mod score;

pub use hits::{Entry, FileLines, Kind, LineCoverage, LineHits};
pub use matching::CoverageMatching;
pub use score::CrapScore;

/// A function of a source file: where it starts and its cyclomatic complexity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Function {
    pub start_line: u32,
    pub end_line: u32,
    pub start_column: u32,
    pub complexity: u32,
}
