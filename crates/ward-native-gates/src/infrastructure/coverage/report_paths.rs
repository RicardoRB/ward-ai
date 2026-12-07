//! Normalises the file names a coverage tool reports.

use crate::domain::path::{normalize_slashes, normalized};
use std::path::{Path, PathBuf};

const FILE_SCHEME: &str = "file://";

/// `reported` relative to `root` with `/` separators, or as given when it lies outside the root.
/// `None` for a blank name.
pub fn relativize(root: &Path, reported: &str) -> Option<String> {
    if reported.trim().is_empty() {
        return None;
    }
    let value = reported.strip_prefix(FILE_SCHEME).unwrap_or(reported);
    // `file:///C:/x` names the drive path `C:/x` on Windows.
    let value = value.strip_prefix('/').filter(|rest| cfg!(windows) && rest.as_bytes().get(1) == Some(&b':')).unwrap_or(value);
    let path = normalized(Path::new(value));
    if !path.is_absolute() {
        return Some(path.to_string_lossy().replace('\\', "/"));
    }
    let absolute = normalized(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
    let mut roots: Vec<PathBuf> = vec![absolute.clone()];
    roots.extend(absolute.canonicalize().ok().filter(|real| *real != absolute));
    let inside = roots.iter().find_map(|base| path.strip_prefix(base).ok());
    Some(inside.map_or_else(|| normalize_slashes(&path), |inside| inside.to_string_lossy().replace('\\', "/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_under_the_root_is_relative_and_one_outside_is_kept() {
        // An absolute root on every platform: Windows needs a drive.
        let (root, drive) = if cfg!(windows) { (Path::new(r"C:\work\app"), "C:") } else { (Path::new("/work/app"), "") };
        assert_eq!(relativize(root, &format!("{drive}/work/app/Sources/A.swift")).as_deref(), Some("Sources/A.swift"));
        let uri = if cfg!(windows) { "file:///C:/work/app/./Sources/../B.swift" } else { "file:///work/app/./Sources/../B.swift" };
        assert_eq!(relativize(root, uri).as_deref(), Some("B.swift"));
        assert_eq!(relativize(root, "Sources/A.swift").as_deref(), Some("Sources/A.swift"));
        assert_eq!(relativize(root, "/elsewhere/C.swift").as_deref(), Some("/elsewhere/C.swift"));
        assert_eq!(relativize(root, "  "), None);
    }
}
