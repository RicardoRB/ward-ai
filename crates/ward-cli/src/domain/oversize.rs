//! The size from which a source file is not analysed (#1198): a generated or vendored file that
//! large costs memory and time out of proportion, whatever its language.
//!
//! The reader checks the size on disk before it reads the file, so an oversized file never enters
//! memory; only a JavaScript or TypeScript file is read up to [`SCRIPT_READ_BYTES`], so that a
//! bundle is still recognised as minified and listed as such. A file that `--path` names or an agent edited is not analysed either: its run fails
//! instead of passing, because skipping it silently would let it past the gate.

/// The largest source file, in bytes, that the `ward` gate analyses. Every file of the corpora is
/// under it unless it is a minified bundle (the largest other one is 853 KB), while a Python file
/// of 1 MB of dense code already takes 3.1 GB and one of 4 MB over 3.5 GB and five minutes of CPU.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// The largest JavaScript or TypeScript file the reader reads, so that a built bundle over
/// [`MAX_FILE_BYTES`] is left out as minified rather than as too large.
pub const SCRIPT_READ_BYTES: u64 = 8 * 1024 * 1024;

/// The size from which the reader does not read a file of `language`.
#[must_use]
pub fn read_limit(script: bool) -> u64 {
    if script { SCRIPT_READ_BYTES } else { MAX_FILE_BYTES }
}

/// The work limit (#1250): a file under [`MAX_FILE_BYTES`] can still be dense, and what costs memory
/// and time is its syntax tree, not its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntaxBudget {
    /// A file smaller than this is not measured: it cannot reach `max_nodes`, so the parse that
    /// measures is spent only on the few large files.
    pub measured_from_bytes: u64,
    /// The most syntax nodes a file may have.
    pub max_nodes: u64,
}

/// The budget of the `ward` gate. `max_nodes` comes from measuring the pinned corpora (every file
/// of 37 projects, no limit): the most syntax nodes of one file, by language, were C# 176,501, Java
/// 197,043, JavaScript 466,859 (a 853 KB unminified library), Kotlin 97,844, Python 48,516, Rust
/// 108,167, Swift 40,777 and TypeScript 170,418. The limit is over twice the largest, so no corpus
/// file reaches it. The densest corpus file has 1.8 nodes per byte and a synthetic file of nested
/// calls or lists about 6, so a file under 64 KiB would need over 15 and is not measured; a dense
/// 1 MiB file, over 3 GB of memory, has over 5 million nodes.
pub const SYNTAX_BUDGET: SyntaxBudget = SyntaxBudget { measured_from_bytes: 64 * 1024, max_nodes: 1_000_000 };

/// The reason a file over [`SYNTAX_BUDGET`] gets in the reports.
pub const TOO_COMPLEX: &str = "too-complex";

/// What the report says of a file over the work limit: the limit it went over, no source text. The
/// parse that measures stops at the limit (#1250), so the file's own node count is not known.
#[must_use]
pub fn describe_nodes(limit: u64) -> String {
    format!("over the limit of {limit} syntax nodes")
}

/// The reason a file over [`MAX_FILE_BYTES`] gets in the reports.
pub const TOO_LARGE: &str = "too-large";

/// What the report says of a file over the limit: its size and the limit, no source text.
#[must_use]
pub fn describe(bytes: u64) -> String {
    format!("{bytes} bytes, over the limit of {MAX_FILE_BYTES} bytes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_description_names_the_nodes_and_the_limit() {
        assert_eq!(describe_nodes(1_000_000), "over the limit of 1000000 syntax nodes");
    }

    #[test]
    fn the_description_names_the_size_and_the_limit() {
        assert_eq!(describe(5_000_000), "5000000 bytes, over the limit of 1048576 bytes");
    }
}
