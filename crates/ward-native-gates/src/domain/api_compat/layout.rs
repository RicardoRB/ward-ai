//! The modules of a Maven or Gradle build and their main Java source directories, read from the
//! text of the build files, so they work at any revision.

use crate::domain::patterns::compiled;
use regex::Regex;
use std::sync::OnceLock;

type Cell = OnceLock<Option<Regex>>;

const MAIN_DEFAULT: &str = "src/main/java";
const KOTLIN_DEFAULT: &str = "src/main/kotlin";

fn first_group(text: &str, cell: &'static Cell, source: &str) -> Option<String> {
    let found = compiled(cell, source)?.captures(text)?;
    found.get(1).map(|m| m.as_str().to_owned())
}

fn add(modules: &mut Vec<String>, directory: &str) {
    let trimmed = directory.strip_prefix("./").unwrap_or(directory);
    let normalized = trimmed.trim_end_matches('/');
    if !normalized.is_empty() && !modules.iter().any(|m| m == normalized) {
        modules.push(normalized.to_owned());
    }
}

/// The directories of the modules a `pom.xml`, or else a `settings.gradle(.kts)`, lists.
#[must_use]
pub fn modules(pom: Option<&str>, gradle_settings: Option<&str>) -> Vec<String> {
    match (pom, gradle_settings) {
        (Some(pom), _) => maven_modules(pom),
        (None, Some(settings)) => gradle_modules(settings),
        (None, None) => Vec::new(),
    }
}

fn maven_modules(pom: &str) -> Vec<String> {
    static COMMENT: Cell = OnceLock::new();
    static MODULE: Cell = OnceLock::new();
    let (Some(comment), Some(module)) = (
        compiled(&COMMENT, r"(?s)<!--.*?-->"),
        compiled(&MODULE, r"<module>\s*([^<]+?)\s*</module>"),
    ) else {
        return Vec::new();
    };
    let plain = comment.replace_all(pom, "");
    let mut found = Vec::new();
    for listed in module.captures_iter(&plain) {
        let listed = &listed[1];
        add(&mut found, listed.strip_suffix("/pom.xml").unwrap_or(listed));
    }
    found
}

fn gradle_modules(settings: &str) -> Vec<String> {
    static INCLUDE: Cell = OnceLock::new();
    static QUOTED: Cell = OnceLock::new();
    let (Some(include), Some(quoted)) = (
        compiled(&INCLUDE, r"(?m)^\s*include\b(.*)$"),
        compiled(&QUOTED, r#"['"]([^'"]+)['"]"#),
    ) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for include in include.captures_iter(settings) {
        for project in quoted.captures_iter(&include[1]) {
            let path = project[1].trim_start_matches(':').replace(':', "/");
            add(&mut found, &path);
        }
    }
    found
}

/// The main source directories of a module, Java then Kotlin, from its `pom.xml` or Gradle script:
/// the Java root, `src/main/kotlin`, and the literal main Kotlin directories of the build file.
#[must_use]
pub fn main_roots(pom: Option<&str>, gradle: Option<&str>) -> Vec<String> {
    static BUILD: Cell = OnceLock::new();
    static MAVEN_MAIN: Cell = OnceLock::new();
    static GRADLE_MAIN: Cell = OnceLock::new();
    let (main, kotlin) = if let Some(pom) = pom {
        let build = first_group(pom, &BUILD, r"(?s)<build>(.*?)</build>").unwrap_or_default();
        let main = first_group(&build, &MAVEN_MAIN, r"<sourceDirectory>\s*([^<$]+?)\s*</sourceDirectory>");
        (main, maven_kotlin(&build))
    } else if let Some(text) = gradle {
        let source = r#"main\s*\{\s*java\s*\{\s*srcDirs?\s*[(=]?\s*\[?\s*['"]([^'"$]+)['"]"#;
        (first_group(text, &GRADLE_MAIN, source), gradle_kotlin(text))
    } else {
        (None, Vec::new())
    };
    let mut roots = vec![main.unwrap_or_else(|| MAIN_DEFAULT.to_owned()), KOTLIN_DEFAULT.to_owned()];
    roots.extend(kotlin);
    roots
}

/// The main `<sourceDir>` values of the kotlin-maven-plugin source lists; one under `src/test` is
/// a test directory.
fn maven_kotlin(build: &str) -> Vec<String> {
    static LISTS: Cell = OnceLock::new();
    static DIR: Cell = OnceLock::new();
    let (Some(lists), Some(dir)) = (
        compiled(&LISTS, r"(?s)<sourceDirs>(.*?)</sourceDirs>"),
        compiled(&DIR, r"<sourceDir>\s*([^<$]+?)\s*</sourceDir>"),
    ) else {
        return Vec::new();
    };
    lists
        .captures_iter(build)
        .flat_map(|list| dir.captures_iter(&list[1]).map(|found| found[1].to_owned()).collect::<Vec<_>>())
        .filter(|path| !path.starts_with("src/test"))
        .collect()
}

/// The `srcDir` values of the Kotlin blocks of the main source set of a Gradle script.
fn gradle_kotlin(text: &str) -> Vec<String> {
    static KOTLIN: Cell = OnceLock::new();
    let source = r#"(main|test)\s*\{\s*(?:java\s*\{[^}]*\}\s*)?kotlin\s*\{\s*srcDirs?\s*[(=]?\s*\[?\s*['"]([^'"$]+)['"]"#;
    let Some(pattern) = compiled(&KOTLIN, source) else {
        return Vec::new();
    };
    pattern
        .captures_iter(text)
        .filter(|found| &found[1] == "main")
        .map(|found| found[2].to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_modules_skip_comments_and_pom_suffixes() {
        let pom = "<modules><!-- <module>old</module> --><module> core </module><module>web/pom.xml</module><module>./core/</module></modules>";
        assert_eq!(modules(Some(pom), Some("include(\"x\")")), ["core", "web"]);
    }

    #[test]
    fn gradle_modules_turn_colons_into_directories() {
        let settings = "rootProject.name = \"p\"\ninclude(\":a\", ':b:c')\n  include \"d\"\n";
        assert_eq!(modules(None, Some(settings)), ["a", "b/c", "d"]);
        assert!(modules(None, None).is_empty());
    }

    #[test]
    fn the_main_root_is_the_default_or_the_configured_directory() {
        assert_eq!(main_roots(None, None), ["src/main/java", "src/main/kotlin"]);
        assert_eq!(main_roots(Some("<project/>"), None), ["src/main/java", "src/main/kotlin"]);
        let pom = "<build><sourceDirectory>lib/src</sourceDirectory></build>";
        assert_eq!(main_roots(Some(pom), None), ["lib/src", "src/main/kotlin"]);
        let gradle = "sourceSets { main { java { srcDirs(\"src/public\") } } }";
        assert_eq!(main_roots(None, Some(gradle)), ["src/public", "src/main/kotlin"]);
        assert_eq!(main_roots(None, Some("plugins {}")), ["src/main/java", "src/main/kotlin"]);
    }

    #[test]
    fn the_literal_main_kotlin_directories_of_the_build_file_are_main_roots() {
        let pom = "<build><plugins><plugin><configuration><sourceDirs><sourceDir>src/kt</sourceDir>\
                   <sourceDir>src/test/kt</sourceDir></sourceDirs></configuration></plugin></plugins></build>";
        assert_eq!(main_roots(Some(pom), None), ["src/main/java", "src/main/kotlin", "src/kt"]);
        let gradle = "sourceSets { main { kotlin { srcDir(\"gen/kt\") } }\n test { kotlin { srcDir(\"t/kt\") } } }";
        assert_eq!(main_roots(None, Some(gradle)), ["src/main/java", "src/main/kotlin", "gen/kt"]);
    }
}
