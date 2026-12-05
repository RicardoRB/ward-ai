//! Lexical path handling, which touches no file.

use std::path::{Component, Path, PathBuf};

/// Removes `.` and resolves `..` against the preceding name, as `Path.normalize` does.
pub fn normalize(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => pop_name(&mut result),
            other => result.push(other),
        }
    }
    result
}

fn pop_name(result: &mut PathBuf) {
    let at_root = matches!(result.components().next_back(), Some(Component::RootDir | Component::Prefix(_)));
    if result.file_name().is_some() {
        result.pop();
    } else if !at_root {
        result.push("..");
    }
}

/// `path` relative to `root` with `/` separators when it is inside it, otherwise as given.
pub fn reported(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_are_resolved_without_touching_the_file_system() {
        assert_eq!(normalize(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
        assert_eq!(normalize(Path::new("/../a")), PathBuf::from("/a"));
        assert_eq!(normalize(Path::new("../a")), PathBuf::from("../a"));
        assert_eq!(normalize(Path::new("a/../..")), PathBuf::from(".."));
    }

    #[test]
    fn a_path_inside_the_root_is_reported_relative_and_others_as_given() {
        assert_eq!(reported(Path::new("/p"), Path::new("/p/src/a.py")), "src/a.py");
        assert_eq!(reported(Path::new("/p"), Path::new("/q/a.py")), "/q/a.py");
    }
}
