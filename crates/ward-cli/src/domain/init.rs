//! The vocabulary of `ward init`: the Ward-owned sections it writes into files users also edit.

use crate::domain::agent::PlannedFileChange;
use std::path::{Path, PathBuf};

/// A block of `file` between two marker lines that Ward owns; `whole_file` sections may only be
/// written to an absent or empty file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedSection {
    pub file: PathBuf,
    pub begin: String,
    pub end: String,
    pub body: String,
    pub whole_file: bool,
}

impl OwnedSection {
    pub fn text(&self) -> String {
        format!("{}\n{}{}\n", self.begin, self.body, self.end)
    }

    /// The conflict message when [`update`] refuses the file.
    pub fn conflict(&self) -> String {
        let reason = if self.whole_file { " exists and is user-owned" } else { " has malformed or duplicate Ward section markers" };
        format!("{}{reason}", self.file.display())
    }
}

/// What applying a section did, enough to roll it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedSectionChange {
    pub file: PathBuf,
    pub existed: bool,
    pub previous: String,
    pub changed: bool,
}

/// Writes owned sections: the port of the init and prompt-hook use cases.
pub trait OwnedSectionGeneration {
    fn plan(&self, section: &OwnedSection) -> Result<PlannedFileChange, String>;
    fn apply(&self, section: &OwnedSection) -> Result<OwnedSectionChange, String>;
    fn rollback(&self, change: &OwnedSectionChange) -> Result<(), String>;
}

/// Reads a text file Ward may edit; `None` when it is absent.
pub trait ConfigurationStorage {
    fn read(&self, file: &Path) -> Option<String>;
}

/// `original` with the section replaced, or appended when it has no markers; `None` when the
/// markers are malformed or duplicated, or a whole-file section meets user content.
pub fn update(section: &OwnedSection, original: &str) -> Option<String> {
    let (start, end) = (original.find(&section.begin), original.find(&section.end));
    let (Some(start), Some(end)) = (start, end) else {
        return if start.is_none() && end.is_none() { append(section, original) } else { None };
    };
    let duplicated = |marker: &str, at: usize| original[at + 1..].contains(marker);
    if end < start || duplicated(&section.begin, start) || duplicated(&section.end, end) {
        return None;
    }
    let after_end = end + section.end.len();
    let after = if original[after_end..].starts_with('\n') { after_end + 1 } else { after_end };
    Some(format!("{}{}{}", &original[..start], section.text(), &original[after..]))
}

fn append(section: &OwnedSection, original: &str) -> Option<String> {
    if original.is_empty() {
        return Some(section.text());
    }
    if section.whole_file {
        return None;
    }
    Some(format!("{original}{}{}", if original.ends_with('\n') { "\n" } else { "\n\n" }, section.text()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(whole_file: bool) -> OwnedSection {
        OwnedSection { file: PathBuf::from("f"), begin: "# b".to_owned(), end: "# e".to_owned(), body: "x\n".to_owned(), whole_file }
    }

    #[test]
    fn appends_replaces_and_refuses() {
        assert_eq!(update(&section(false), "").as_deref(), Some("# b\nx\n# e\n"));
        assert_eq!(update(&section(false), "a").as_deref(), Some("a\n\n# b\nx\n# e\n"));
        assert_eq!(update(&section(false), "a\n").as_deref(), Some("a\n\n# b\nx\n# e\n"));
        assert_eq!(update(&section(false), "a\n# b\nold\n# e\nz\n").as_deref(), Some("a\n# b\nx\n# e\nz\n"));
        assert_eq!(update(&section(false), "# e\n# b\n"), None);
        assert_eq!(update(&section(false), "# b\n# e\n# b\n"), None);
        assert_eq!(update(&section(false), "# b\n"), None);
        assert_eq!(update(&section(true), "user"), None);
        assert_eq!(section(true).conflict(), "f exists and is user-owned");
    }
}
