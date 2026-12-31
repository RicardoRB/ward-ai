//! The directory walk every project scan shares: how deep build files are looked for, and which
//! directories are skipped.

use std::fs;
use std::path::Path;

/// How many directories below the repository root build files are looked for.
pub const MAX_SEARCH_DEPTH: usize = 4;
const SKIPPED: [&str; 8] = ["node_modules", "target", "build", "dist", "out", "Pods", "Carthage", "DerivedData"];
const SKIPPED_BUNDLES: [&str; 3] = [".xcodeproj", ".xcworkspace", ".xcassets"];

/// Whether a directory name is one that project scans skip.
pub fn skipped(name: &str) -> bool {
    name.starts_with('.') || SKIPPED.contains(&name) || SKIPPED_BUNDLES.iter().any(|bundle| name.ends_with(bundle))
}

/// Whether `path` is a directory that holds no project of its own: the output of a build, the
/// packages of another toolchain or a hidden one. A walk with no depth limit skips it.
pub fn skipped_output(path: &Path) -> bool {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    name.starts_with('.') || ["node_modules", "bin", "obj"].contains(&name.as_str()) || path.join("CACHEDIR.TAG").is_file()
}

/// The directories at most `depth` below `root`, `root` first, without the skipped ones and what
/// is below them. Links are not followed.
pub fn directories_below(root: &Path, depth: usize) -> Vec<std::path::PathBuf> {
    let mut found = vec![root.to_path_buf()];
    collect(root, depth, &mut found);
    found
}

fn collect(dir: &Path, depth: usize, found: &mut Vec<std::path::PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<_> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| !skipped(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    children.sort();
    for child in children {
        found.push(child.clone());
        collect(&child, depth - 1, found);
    }
}
