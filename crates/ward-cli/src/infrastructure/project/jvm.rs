//! What Maven and Gradle projects share: the JVM languages of the source folders and the framework
//! a group id or build script names.

use crate::domain::doctor::java_feature;
use crate::domain::project::{Framework, Language};
use regex::Regex;
use super::walk::{MAX_SEARCH_DEPTH, skipped};
use std::fs;
use std::path::Path;

/// Modules sit up to this many directories below the project, plus `src/main/<language>`.
const SOURCE_DEPTH: usize = MAX_SEARCH_DEPTH + 3;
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

/// The Java release the project at `root` compiles for, from its `pom.xml`, else from its Gradle
/// build script; none when neither names one.
pub fn java_release(root: &Path) -> Option<u32> {
    let read = |name: &str| fs::read_to_string(root.join(name)).ok();
    if let Some(pom) = read("pom.xml") {
        return maven_release(&pom);
    }
    ["build.gradle.kts", "build.gradle"].iter().find_map(|name| read(name)).and_then(|script| gradle_release(&script))
}

/// The Java release of the first of `maven.compiler.release`, `maven.compiler.source` and
/// `java.version` the pom sets.
pub fn maven_release(pom: &str) -> Option<u32> {
    ["maven.compiler.release", "maven.compiler.source", "java.version"].iter().find_map(|name| {
        let value = Regex::new(&format!(r"<{}>\s*([^<]*?)\s*</{}>", regex::escape(name), regex::escape(name))).ok()?.captures(pom)?[1].to_owned();
        if value.starts_with("${") { None } else { java_feature(&value) }
    })
}

/// The Java release of the first toolchain, `release`, or `sourceCompatibility` the script sets.
pub fn gradle_release(script: &str) -> Option<u32> {
    let patterns = [r"JavaLanguageVersion\.of\(\s*(\d+)\s*\)", r"release(?:\.set\(\s*|\s*=\s*)(\d+)", r"sourceCompatibility\s*=?\s*JavaVersion\.VERSION_(\d+(?:_\d+)?)", r#"sourceCompatibility\s*=?\s*JavaVersion\.toVersion\(\s*['"]?([\d.]+)"#, r#"sourceCompatibility\s*=?\s*['"]?(\d[\d.]*)"#];
    patterns.iter().find_map(|pattern| Regex::new(pattern).ok()?.captures(script).map(|found| found[1].replace('_', "."))).and_then(|value| java_feature(&value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_comes_from_the_pom_else_from_the_gradle_script() {
        let root = std::env::temp_dir().join(format!("ward-java-release-{}", std::process::id()));
        fs::create_dir_all(&root).expect("dir");
        assert_eq!(java_release(&root), None);
        fs::write(root.join("build.gradle.kts"), "java { toolchain { languageVersion = JavaLanguageVersion.of(21) } }").expect("script");
        assert_eq!(java_release(&root), Some(21));
        fs::write(root.join("pom.xml"), "<properties><maven.compiler.release>17</maven.compiler.release></properties>").expect("pom");
        assert_eq!(java_release(&root), Some(17));
        fs::remove_dir_all(root).ok();
    }
}
