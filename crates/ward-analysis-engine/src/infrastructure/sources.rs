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

#[cfg(test)]
mod tests {
    use super::{built_in_pattern_report_in, rust_sources};
    use std::fs;
    use std::path::PathBuf;

    /// A fresh folder with `a.rs`, `notes.txt` and `deep/b.rs`.
    fn tree(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-engine-sources-{name}-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join("deep")).expect("folder");
        fs::write(dir.join("a.rs"), "ascii(\"x+\")").expect("file");
        fs::write(dir.join("notes.txt"), "ascii(\"ignored\")").expect("file");
        fs::write(dir.join("deep").join("b.rs"), "ascii(\"y(\")").expect("file");
        dir
    }

    #[test]
    fn every_rust_file_below_a_folder_is_read_and_no_other_file() {
        let dir = tree("read");
        let mut texts = rust_sources(&dir).expect("readable");
        texts.sort();
        assert_eq!(texts, ["ascii(\"x+\")", "ascii(\"y(\")"]);
        assert!(rust_sources(&dir.join("missing")).is_err());
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    }

    #[test]
    fn the_pattern_report_of_a_folder_counts_and_lists_the_broken_literals() {
        let dir = tree("report");
        let (found, broken) = built_in_pattern_report_in(&dir, &["ascii"]).expect("readable");
        assert_eq!((found, broken), (2, vec!["y(".to_owned()]));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    }
}
