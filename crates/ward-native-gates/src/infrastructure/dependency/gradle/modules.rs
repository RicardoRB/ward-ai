//! The projects of a Gradle build: the root and every folder below it with a build script.

use crate::infrastructure::dependency::globs::directories_to;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 6;
const SKIPPED: [&str; 4] = ["build", "node_modules", "buildSrc", "out"];
const SCRIPTS: [&str; 2] = ["build.gradle.kts", "build.gradle"];

/// The module paths relative to the root: `""` first, then the others sorted.
pub fn paths(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = directories_to(root, MAX_DEPTH)
        .into_iter()
        .filter(|dir| !skipped(root, dir) && build_script(dir).is_some())
        .filter_map(|dir| dir.strip_prefix(root).ok().map(|rest| rest.to_string_lossy().replace('\\', "/")))
        .collect();
    found.sort();
    found.insert(0, String::new());
    found
}

pub fn join(first: &str, second: &str) -> String {
    if first.is_empty() { second.to_owned() } else { format!("{first}/{second}") }
}

/// The build script of a folder: the Kotlin one first.
pub fn build_script(dir: &Path) -> Option<&'static str> {
    SCRIPTS.into_iter().find(|name| dir.join(name).is_file())
}

pub fn dir(root: &Path, module: &str) -> PathBuf {
    if module.is_empty() { root.to_path_buf() } else { root.join(module) }
}

fn skipped(root: &Path, dir: &Path) -> bool {
    dir.strip_prefix(root).is_ok_and(|rest| rest.components().any(|part| {
        let name = part.as_os_str().to_string_lossy();
        name.starts_with('.') || SKIPPED.contains(&name.as_ref())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn modules_are_the_folders_with_a_build_script_except_hidden_and_build_output() {
        let root = std::env::temp_dir().join(format!("ward-gradle-modules-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        for file in ["build.gradle", "app/build.gradle.kts", "lib/build.gradle", "lib/nested/build.gradle", "build/gen/build.gradle", ".hidden/build.gradle", "buildSrc/build.gradle", "docs/readme"] {
            fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            fs::write(root.join(file), "").unwrap();
        }
        let found = paths(&root);
        assert_eq!(build_script(&root.join("app")), Some("build.gradle.kts"));
        assert_eq!(build_script(&root.join("docs")), None);
        assert_eq!(dir(&root, ""), root);
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        assert_eq!(found, ["", "app", "lib", "lib/nested"]);
        assert_eq!((join("", "a"), join("m", "a")), ("a".to_owned(), "m/a".to_owned()));
    }
}
