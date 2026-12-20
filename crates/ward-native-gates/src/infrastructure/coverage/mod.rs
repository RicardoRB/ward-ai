//! Reads coverage reports (lcov, JaCoCo XML) and lists the files a coverage gate looks at.

mod android;
mod cobertura;
mod files;
mod jacoco;
mod lcov;
mod llvm_cov;
mod report_paths;
mod xccov;
mod xml;

pub use android::read as read_android_jacoco;
pub use files::{matching, modified, module_directories};
pub use llvm_cov::read as read_llvm_cov;
pub use xccov::read as read_xccov;

use crate::domain::coverage::LineHits;
use std::fs;
use std::path::Path;

const HEAD_BYTES: usize = 256;

/// Reads the report at `path`, picking the reader by the head of the file.
///
/// # Errors
/// Fails with a message that names the report when it cannot be read or parsed.
pub fn read_report(path: &Path) -> Result<LineHits, String> {
    let shown = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let bytes = fs::read(path).map_err(|_| format!("Cannot read {shown}"))?;
    let text = String::from_utf8_lossy(&bytes).replace('\u{feff}', "");
    let head: String = text.chars().take(HEAD_BYTES).collect();
    // Cobertura first: its XML declaration also looks like a JaCoCo report.
    if cobertura::accepts(&head) {
        cobertura::read(path, &text)
    } else if jacoco::accepts(&head) {
        jacoco::read(path, &text)
    } else if lcov::accepts(&head) {
        lcov::read(path, &text)
    } else {
        Err(format!("{shown} is neither a JaCoCo XML report nor an lcov report"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_picks_the_reader_and_unknown_files_are_named() {
        let dir = std::env::temp_dir().join(format!("ward-readreport-{}", std::process::id()));
        assert!(fs::create_dir_all(&dir).is_ok());
        let write = |name: &str, body: &str| {
            assert!(fs::write(dir.join(name), body).is_ok());
            dir.join(name)
        };
        assert_eq!(read_report(&write("a.lcov", "\u{feff}SF:a\nDA:1,1\nend_of_record\n")).map(|hits| hits.entries.len()), Ok(1));
        assert_eq!(read_report(&write("b.xml", "<report><package name=\"p\"><sourcefile name=\"F\"><line nr=\"1\" ci=\"1\"/></sourcefile></package></report>")).map(|hits| hits.entries.len()), Ok(1));
        let cobertura = "<?xml version=\"1.0\"?><coverage><packages><package><classes><class filename=\"a.cs\"><lines><line number=\"1\" hits=\"1\"/></lines></class></classes></package></packages></coverage>";
        assert_eq!(read_report(&write("d.xml", cobertura)).map(|hits| hits.entries.len()), Ok(1));
        assert_eq!(read_report(&write("c.json", "{}")).unwrap_err(), "c.json is neither a JaCoCo XML report nor an lcov report");
        assert_eq!(read_report(&dir.join("gone")).unwrap_err(), "Cannot read gone");
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
