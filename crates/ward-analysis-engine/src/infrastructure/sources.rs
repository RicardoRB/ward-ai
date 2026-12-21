//! Reads the Rust sources of a crate for the tests that check what is written in them.

use crate::domain::regex::built_in_pattern_report;
use std::io;
use std::path::Path;

/// The text of every `.rs` file below `dir`.
///
/// # Errors
/// When a folder or a file cannot be read.
pub fn rust_sources(dir: &Path) -> io::Result<Vec<String>> {
    let mut found = Vec::new();
    collect(dir, &mut found)?;
    Ok(found)
}

fn collect(dir: &Path, found: &mut Vec<String>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(std::fs::read_to_string(&path)?);
        }
    }
    Ok(())
}

/// How many string literals follow one of `constructors` in the sources below `dir`, and those
/// among them that the `regex` crate rejects.
///
/// # Errors
/// When a folder or a file below `dir` cannot be read.
pub fn built_in_pattern_report_in(
    dir: &Path,
    constructors: &[&str],
) -> io::Result<(usize, Vec<String>)> {
    Ok(built_in_pattern_report(&rust_sources(dir)?, constructors))
}
