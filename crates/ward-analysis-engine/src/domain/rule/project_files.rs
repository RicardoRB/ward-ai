//! The manifest files of a project that a project check may read.
use std::collections::{BTreeMap, BTreeSet};

/// The text of the manifest files of a project that a project check may read, by project-relative
/// path, and the paths of every other file that exists. The collections are owned, so the check
/// sees a fixed view of the run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectFiles {
    texts: BTreeMap<String, String>,
    existing: BTreeSet<String>,
}

impl ProjectFiles {
    /// The files with these texts, by project-relative path with `/` separators; every text path
    /// also exists.
    #[must_use]
    pub fn new(texts: BTreeMap<String, String>) -> Self {
        Self::with_existing(texts, BTreeSet::new())
    }

    /// The files with these texts, and the paths of the files that exist. A file may exist without
    /// its text being read.
    #[must_use]
    pub const fn with_existing(
        texts: BTreeMap<String, String>,
        existing: BTreeSet<String>,
    ) -> Self {
        Self { texts, existing }
    }

    /// The view of a project with no manifest files.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// The text of `path`, or none when the project has no such file.
    #[must_use]
    pub fn text(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(String::as_str)
    }

    /// Whether the project has a file at `path`, whether or not its text is read.
    #[must_use]
    pub fn contains(&self, path: &str) -> bool {
        self.texts.contains_key(path) || self.existing.contains(path)
    }

    /// The paths of every file that exists, read or not, in order.
    #[must_use]
    pub fn existing_paths(&self) -> BTreeSet<&str> {
        self.texts
            .keys()
            .chain(&self.existing)
            .map(String::as_str)
            .collect()
    }

    /// The paths of the files whose text is read, in order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_exists_whether_or_not_its_text_is_read() {
        let texts = BTreeMap::from([("package.json".to_owned(), "{}".to_owned())]);
        let files = ProjectFiles::with_existing(texts, BTreeSet::from(["a.css".to_owned()]));
        assert_eq!(files.text("package.json"), Some("{}"));
        assert_eq!(files.text("a.css"), None);
        assert!(files.contains("a.css") && files.contains("package.json"));
        assert!(!files.contains("b.css"));
        assert_eq!(
            files.existing_paths(),
            BTreeSet::from(["a.css", "package.json"])
        );
        assert_eq!(files.paths().collect::<Vec<_>>(), ["package.json"]);
        assert_eq!(ProjectFiles::empty().existing_paths().len(), 0);
    }
}
