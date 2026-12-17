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
    fn the_description_names_the_size_and_the_limit() {
        assert_eq!(describe(5_000_000), "5000000 bytes, over the limit of 1048576 bytes");
    }
}
