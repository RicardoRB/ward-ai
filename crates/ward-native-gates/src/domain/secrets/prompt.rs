//! What an agent prompt carries, and where a rule found a secret in it. A finding never holds the
//! secret.

use std::path::{Component, Path, PathBuf};
use ward_analysis_engine::domain::regex::JavaRegex;

/// The typed message, which has no path, and the files it attaches or references, by the path the
/// agent gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptInput {
    pub message: String,
    pub files: Vec<String>,
}

impl PromptInput {
    /// A prompt with a message and no attached file.
    #[must_use]
    pub fn message(message: &str) -> Self {
        Self { message: message.to_owned(), files: Vec::new() }
    }
}

/// Where a rule matched: `file` is `None` for the message; `line` and `column` are 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptFinding {
    pub file: Option<String>,
    pub rule_id: String,
    pub line: u32,
    pub column: u32,
}

/// An `@path` in the message.
const REFERENCE: &str = r"(?<![\w@])@([\w./~+-][\w./~+-]*)";

/// The distinct root-relative paths (with `/`) of the files the prompt attaches or references, in
/// order. One that names no file is dropped when the files are read; a path outside `root` is
/// never returned.
#[must_use]
pub fn relative_files(root: &Path, input: &PromptInput) -> Vec<String> {
    let base = lexical(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
    let mut found = Vec::new();
    let mut add = |file: &str| {
        let resolved = lexical(&base.join(file));
        let Ok(inside) = resolved.strip_prefix(&base) else { return };
        let shown = inside.to_string_lossy().replace('\\', "/");
        if !shown.is_empty() && !found.contains(&shown) {
            found.push(shown);
        }
    };
    input.files.iter().for_each(|file| add(file));
    if let Ok(pattern) = JavaRegex::new(REFERENCE) {
        pattern.captures_all(&input.message).iter().for_each(|reference| add(reference.text(1)));
    }
    found
}

/// Resolves `.` and `..` without touching the filesystem, as `Path#normalize` does.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_and_attached_files_become_distinct_root_relative_paths() {
        let root = Path::new("/work/project");
        let input = PromptInput { message: "see @src/a.txt and @./src/a.txt, mail a@b.com, @@x, @../out/c.txt, @/etc/passwd".to_owned(), files: vec!["notes/n.md".to_owned(), "/work/project/src/a.txt".to_owned()] };
        assert_eq!(relative_files(root, &input), ["notes/n.md", "src/a.txt"]);
        assert!(relative_files(root, &PromptInput::message("no reference")).is_empty());
        assert!(relative_files(root, &PromptInput::message("@.")).is_empty());
    }
}
