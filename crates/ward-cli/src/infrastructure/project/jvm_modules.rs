//! The module folders of a JVM project, as 0.12.x lists them for its source layout: the root, each
//! Maven module with Java sources, and each Gradle module that applies Kotlin or (with Java sources)
//! Java; buildSrc and nested settings builds are left out.

use super::{gradle, jvm, maven, walk};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const JAVA_SOURCES: [&str; 2] = ["src/main/java", "src/test/java"];

fn kotlin_jvm() -> &'static StdBuiltin {
    static PATTERN: OnceLock<StdBuiltin> = OnceLock::new();
    PATTERN.get_or_init(|| StdBuiltin::new(r#"org\.jetbrains\.kotlin\.jvm|kotlin\(\s*"jvm"\s*\)|alias\s*\([^)]*kotlin[.-]jvm"#))
}

fn java() -> &'static StdBuiltin {
    static PATTERN: OnceLock<StdBuiltin> = OnceLock::new();
    PATTERN.get_or_init(|| StdBuiltin::new(r#"[`'"](java|java-library)[`'"]|apply\s+plugin:\s*['"]java['"]"#))
}

fn has_java_sources(dir: &Path) -> bool {
    JAVA_SOURCES.iter().any(|source| dir.join(source).is_dir())
}

fn placed(dir: &Path) -> bool {
    let script = gradle::script_text(dir);
    kotlin_jvm().is_match(&script) || (java().is_match(&script) && has_java_sources(dir))
}

/// Whether a build script applies the Java or the Kotlin JVM plugin itself.
pub fn applies_jvm(script: &str) -> bool {
    java().is_match(script) || kotlin_jvm().is_match(script)
}

/// The Gradle modules below `root` whose own script applies Kotlin or (with Java sources) Java,
/// sorted; init places the coverage and mutation gates in each.
pub fn gradle_kotlin_modules(root: &Path) -> Vec<PathBuf> {
    walk::directories_below(root, walk::MAX_SEARCH_DEPTH).into_iter().filter(|dir| dir != root && !gradle::nested(root, dir) && placed(dir)).collect()
}

/// The Gradle modules below `root` whose own script applies the Android Gradle Plugin.
pub fn gradle_android_modules(root: &Path) -> Vec<PathBuf> {
    gradle::android_modules(root)
}

/// The Gradle modules with a script that init places nothing in, relative to `root`.
pub fn gradle_skipped_modules(root: &Path) -> Vec<String> {
    walk::directories_below(root, walk::MAX_SEARCH_DEPTH)
        .into_iter()
        .filter(|dir| dir != root && !gradle::nested(root, dir) && gradle::script_file(dir).is_some() && !placed(dir) && !gradle::applies_android(&gradle::script_text(dir)))
        .map(|dir| dir.strip_prefix(root).unwrap_or(&dir).display().to_string())
        .collect()
}

/// The module folders a Maven aggregator at `root` lists, as 0.12.x's `MavenJavaModules` reads them
/// (any `<module>` element), that have a `pom.xml`.
fn maven_declared(root: &Path) -> Vec<PathBuf> {
    static MODULE: OnceLock<StdBuiltin> = OnceLock::new();
    let pattern = MODULE.get_or_init(|| StdBuiltin::new(r"<module>\s*([^<\s]+)\s*</module>"));
    let pom = std::fs::read_to_string(root.join("pom.xml")).unwrap_or_default();
    pattern.captures_iter(&pom).map(|found| crate::domain::paths::normalize(&root.join(&found[1]))).filter(|dir| dir.join("pom.xml").is_file()).collect()
}

/// The modules of the Maven aggregator at `root` with Java sources, in declaration order; init
/// places the coverage and mutation plugins in each.
pub fn maven_java_modules(root: &Path) -> Vec<PathBuf> {
    maven_declared(root).into_iter().filter(|dir| has_java_sources(dir)).collect()
}

/// The modules of the Maven aggregator at `root` without Java sources, relative to `root`.
pub fn maven_skipped_modules(root: &Path) -> Vec<String> {
    maven_declared(root).into_iter().filter(|dir| !has_java_sources(dir)).map(|dir| dir.strip_prefix(root).unwrap_or(&dir).display().to_string()).collect()
}

/// Whether the project or its modules have Kotlin sources.
pub fn has_kotlin_sources(root: &Path) -> bool {
    jvm::source_languages(root).contains(&crate::domain::project::Language::Kotlin)
}

/// The module folders below `root`, the root first, each once.
pub fn jvm_modules(root: &Path) -> Vec<PathBuf> {
    let mut modules = vec![root.to_path_buf()];
    let maven = maven::modules(root).into_iter().filter(|dir| dir.join("pom.xml").is_file() && has_java_sources(dir));
    let gradle = walk::directories_below(root, walk::MAX_SEARCH_DEPTH).into_iter().filter(|dir| dir != root && !gradle::nested(root, dir) && placed(dir));
    for module in maven.chain(gradle) {
        if !modules.contains(&module) {
            modules.push(module);
        }
    }
    modules
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn maven_modules_with_java_sources_and_kotlin_gradle_modules_are_listed() {
        let root = std::env::temp_dir().join(format!("ward-jvm-modules-{}", std::process::id()));
        let files = [
            ("pom.xml", "<project><modules><module>core</module><module>docs</module></modules></project>"),
            ("core/pom.xml", "<project/>"),
            ("docs/pom.xml", "<project/>"),
            ("app/build.gradle.kts", "plugins { kotlin(\"jvm\") }"),
            ("lib/build.gradle", "plugins { id 'java' }"),
            ("buildSrc/build.gradle.kts", "plugins { kotlin(\"jvm\") }"),
        ];
        for (file, text) in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        fs::create_dir_all(root.join("core/src/main/java")).unwrap();
        let found: Vec<String> = jvm_modules(&root).iter().map(|dir| dir.strip_prefix(&root).unwrap().display().to_string()).collect();
        let (maven, skipped) = (maven_java_modules(&root), maven_skipped_modules(&root));
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, ["", "core", "app"]);
        assert_eq!((maven, skipped), (vec![root.join("core")], vec!["docs".to_owned()]));
    }
}
