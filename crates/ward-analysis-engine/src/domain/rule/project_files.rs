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

/// Whether a project file is one a check wants read: a pattern without `/` is an exact file name
/// or a `prefix*suffix` glob of the file name; a pattern with `/` is a glob of the whole
/// project-relative path, whose `*` stays inside one folder.
#[must_use]
pub fn is_wanted(patterns: &BTreeSet<String>, relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    patterns.iter().any(|pattern| {
        if pattern.contains('/') {
            glob_matches(pattern, relative, true)
        } else {
            glob_matches(pattern, name, false)
        }
    })
}

/// Whether a folder, hidden or not, holds files that a path pattern wants, so a walk enters it: the
/// folder names the leading folders of the pattern, a `*` folder of the pattern matching any one.
#[must_use]
pub fn leads_to_wanted(patterns: &BTreeSet<String>, folder: &str) -> bool {
    let names: Vec<&str> = folder.split('/').collect();
    patterns.iter().any(|pattern| {
        let parts: Vec<&str> = pattern.split('/').collect();
        parts.len() > names.len()
            && names.iter().zip(&parts).all(|(name, part)| glob_matches(part, name, true))
    })
}

fn glob_matches(pattern: &str, text: &str, within_folder: bool) -> bool {
    let Some((prefix, suffix)) = pattern.split_once('*') else {
        return pattern == text;
    };
    text.len() >= prefix.len() + suffix.len()
        && text.starts_with(prefix)
        && text.ends_with(suffix)
        && !(within_folder && text[prefix.len()..text.len() - suffix.len()].contains('/'))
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

    #[test]
    fn a_path_pattern_stays_in_its_folder_and_a_name_pattern_ignores_folders() {
        let patterns: BTreeSet<String> = ["package.json", "tsconfig.*.json", ".github/workflows/*.yml", ".husky/*"]
            .map(str::to_owned)
            .into();
        assert!(is_wanted(&patterns, "a/b/package.json"));
        assert!(is_wanted(&patterns, "a/tsconfig.app.json"));
        assert!(is_wanted(&patterns, ".github/workflows/ci.yml"));
        assert!(!is_wanted(&patterns, ".github/workflows/sub/ci.yml"));
        assert!(!is_wanted(&patterns, "docs/.github/workflows/ci.yml"));
        assert!(is_wanted(&patterns, ".husky/pre-commit") && !is_wanted(&patterns, ".husky/_/h"));
        assert!(leads_to_wanted(&patterns, ".github") && leads_to_wanted(&patterns, ".github/workflows"));
        let actions: BTreeSet<String> = [".github/actions/*/action.yml"].map(str::to_owned).into();
        assert!(leads_to_wanted(&actions, ".github/actions/setup"));
        assert!(is_wanted(&actions, ".github/actions/setup/action.yml"));
        assert!(!leads_to_wanted(&actions, ".github/actions/setup/deep") && !leads_to_wanted(&actions, "src"));
        assert!(!leads_to_wanted(&patterns, ".vscode"));
    }
}
