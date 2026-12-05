//! What Maven and Gradle projects share: the JVM languages of the source folders and the framework
//! a group id or build script names.

use crate::domain::project::{Framework, Language};
use std::fs;
use std::path::Path;

/// How many directories below the repository root build files are looked for.
pub const MAX_SEARCH_DEPTH: usize = 4;
/// Modules sit up to this many directories below the project, plus `src/main/<language>`.
const SOURCE_DEPTH: usize = MAX_SEARCH_DEPTH + 3;
const SKIPPED: [&str; 8] = ["node_modules", "target", "build", "dist", "out", "Pods", "Carthage", "DerivedData"];
const SKIPPED_BUNDLES: [&str; 3] = [".xcodeproj", ".xcworkspace", ".xcassets"];
/// The group ids that mark a JVM framework; the first framework whose group matches wins.
const GROUPS: [(Framework, &str); 7] = [
    (Framework::SpringBoot, "org.springframework.boot"),
    (Framework::Quarkus, "io.quarkus"),
    (Framework::Micronaut, "io.micronaut"),
    (Framework::Helidon, "io.helidon"),
    (Framework::Dropwizard, "io.dropwizard"),
    (Framework::Javalin, "io.javalin"),
    (Framework::Ktor, "io.ktor"),
];

/// Whether a directory name is one that project scans skip.
pub fn skipped(name: &str) -> bool {
    name.starts_with('.') || SKIPPED.contains(&name) || SKIPPED_BUNDLES.iter().any(|bundle| name.ends_with(bundle))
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

/// The languages found in `src/main/java` and `src/main/kotlin` of the project and its modules,
/// Java first; a project without sources counts as Java.
pub fn source_languages(dir: &Path) -> Vec<Language> {
    let (mut java, mut kotlin) = (false, false);
    scan_sources(dir, 0, &mut java, &mut kotlin);
    match (java, kotlin) {
        (true, true) => vec![Language::Java, Language::Kotlin],
        (false, true) => vec![Language::Kotlin],
        _ => vec![Language::Java],
    }
}

/// Java unless the project has only Kotlin sources.
pub fn primary(languages: &[Language]) -> Language {
    if languages.contains(&Language::Java) { Language::Java } else { Language::Kotlin }
}

// A directory at the depth limit is never looked at, as the walk of 0.12.x does not look at it.
fn scan_sources(dir: &Path, level: usize, java: &mut bool, kotlin: &mut bool) {
    if level >= SOURCE_DEPTH || (*java && *kotlin) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) || skipped(&entry.file_name().to_string_lossy()) {
            continue;
        }
        let path = entry.path();
        if level + 1 < SOURCE_DEPTH && source_language(&path, java, kotlin) {
            continue;
        }
        scan_sources(&path, level + 1, java, kotlin);
    }
}

fn source_language(path: &Path, java: &mut bool, kotlin: &mut bool) -> bool {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let named = |dir: Option<&Path>, expected: &str| dir.and_then(Path::file_name).is_some_and(|name| name == expected);
    let main = path.parent();
    if !named(main, "main") || !named(main.and_then(Path::parent), "src") {
        return false;
    }
    match name.as_str() {
        "java" => *java = true,
        "kotlin" => *kotlin = true,
        _ => return false,
    }
    true
}

/// The framework whose group the build script text mentions.
pub fn framework_of_script(script: &str) -> Framework {
    GROUPS.iter().find(|(_, group)| script.contains(group)).map_or(Framework::None, |(framework, _)| *framework)
}

/// The framework a POM groupId is, or is below.
pub fn framework_of_group_ids(group_ids: &[String]) -> Framework {
    GROUPS
        .iter()
        .find(|(_, group)| group_ids.iter().any(|id| id == group || id.starts_with(&format!("{group}."))))
        .map_or(Framework::None, |(framework, _)| *framework)
}
