//! The top-level `[exclude] paths` list of `ward-rules.toml`: files no rule looks at.
use super::config_file::RuleConfigFile;
use super::problems::Problems;
use crate::domain::regex::JavaRegex;
use crate::domain::rule::exclude_glob;

/// The compiled globs of `[exclude] paths`, matched against project-relative paths.
#[derive(Debug, Clone, Default)]
pub struct GlobalExcludes {
    patterns: Vec<JavaRegex>,
}

impl GlobalExcludes {
    /// No path is excluded.
    #[must_use]
    pub const fn none() -> Self {
        Self { patterns: Vec::new() }
    }

    pub(super) fn compile(globs: &[String], problems: &mut Problems) -> Self {
        let mut patterns = Vec::new();
        for glob in globs {
            match exclude_glob(glob) {
                Ok(regex) => patterns.push(regex),
                Err(_) => problems.add("[exclude]", "paths", &format!("invalid glob \"{glob}\"")),
            }
        }
        Self { patterns }
    }

    /// The list of `file`, for a reader that does not resolve the rules, such as `ward format`.
    ///
    /// # Errors
    /// Every problem of the file, shape problems and invalid globs, each naming the file.
    pub fn of(file: &RuleConfigFile) -> Result<Self, Vec<String>> {
        let mut problems = Problems::new(file.name(), file.problems());
        let excludes = Self::compile(file.exclude_paths(), &mut problems);
        if problems.messages().is_empty() { Ok(excludes) } else { Err(problems.messages().to_vec()) }
    }

    /// Whether `path` is in the list; a `\` separator reads as `/`, so a Windows path matches.
    #[must_use]
    pub fn excludes(&self, path: &str) -> bool {
        if self.patterns.is_empty() {
            return false;
        }
        let path = path.replace('\\', "/");
        self.patterns.iter().any(|pattern| pattern.is_whole_match(&path))
    }

    /// Whether the list is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }
}
