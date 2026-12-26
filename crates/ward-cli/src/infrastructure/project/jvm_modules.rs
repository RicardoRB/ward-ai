//! The module folders of a JVM project, as 0.12.x lists them for its source layout: the root, each
//! Maven module with Java sources, and each Gradle module that applies Kotlin or has JVM sources;
//! buildSrc and nested settings builds are left out.

use super::{gradle, jvm, maven, walk};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const JVM_SOURCES: [&str; 4] = ["src/main/java", "src/test/java", "src/main/kotlin", "src/test/kotlin"];

fn kotlin_jvm() -> &'static StdBuiltin {
    static PATTERN: OnceLock<StdBuiltin> = OnceLock::new();
    PATTERN.get_or_init(|| StdBuiltin::new(r#"org\.jetbrains\.kotlin\.jvm|kotlin\(\s*"jvm"\s*\)|alias\s*\([^)]*kotlin[.-]jvm"#))
}

fn java() -> &'static StdBuiltin {
    static PATTERN: OnceLock<StdBuiltin> = OnceLock::new();
    PATTERN.get_or_init(|| StdBuiltin::new(r#"[`'"](java|java-library|application)[`'"]|plugins\s*\{[^}]*?\b(java|application)\s*[;}\n]"#))
}

fn has_jvm_sources(dir: &Path) -> bool {
    JVM_SOURCES.iter().any(|source| dir.join(source).is_dir())
}

fn maven_has_java_sources(root: &Path, dir: &Path) -> bool {
    maven::source_folders(root, dir).iter().any(|source| source.is_dir())
}

/// Whether init places the module gates in `dir`: its script applies Kotlin, or it has the sources
/// of a JVM module, whose plugin may come from a convention plugin or from the root script.
fn placed(dir: &Path) -> bool {
    let script = gradle::script_text(dir);
    kotlin_jvm().is_match(&script) || (gradle::has_build(dir) && has_jvm_sources(dir) && !gradle::applies_android(&script))
}

/// Whether a build script applies the Java or the Kotlin JVM plugin itself.
pub fn applies_jvm(script: &str) -> bool {
    java().is_match(script) || kotlin_jvm().is_match(script)
}

/// The Gradle modules below `root` whose own script applies Kotlin or that have JVM sources,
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
    maven_declared(root).into_iter().filter(|dir| maven_has_java_sources(root, dir)).collect()
}

/// The modules of the Maven aggregator at `root` without Java sources, relative to `root`.
pub fn maven_skipped_modules(root: &Path) -> Vec<String> {
    maven_declared(root).into_iter().filter(|dir| !maven_has_java_sources(root, dir)).map(|dir| dir.strip_prefix(root).unwrap_or(&dir).display().to_string()).collect()
}

/// Whether the project or its modules have Kotlin sources.
pub fn has_kotlin_sources(root: &Path) -> bool {
    jvm::source_languages(root).contains(&crate::domain::project::Language::Kotlin)
}

/// The module folders below `root`, the root first, each once.
pub fn jvm_modules(root: &Path) -> Vec<PathBuf> {
    let mut modules = vec![root.to_path_buf()];
    let maven = maven::modules(root).into_iter().filter(|dir| dir.join("pom.xml").is_file() && maven_has_java_sources(root, dir));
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
    fn a_script_that_applies_a_jvm_plugin_is_recognized_in_every_form() {
        for script in ["plugins { java }", "plugins {\n    application\n}\n", "plugins {\n    id(\"x\")\n    java\n    jacoco\n}", "plugins { `java-library` }", "plugins { id 'application' }", "apply plugin: 'java'", "plugins { kotlin(\"jvm\") }"] {
            assert!(applies_jvm(script), "{script}");
        }
        for script in ["plugins { base }\njava { }", "plugins { id(\"com.android.application\") }", "plugins { id(\"x.java-conventions\") }"] {
            assert!(!applies_jvm(script), "{script}");
        }
    }

    #[test]
    fn a_gradle_module_with_sources_and_a_convention_plugin_is_placed() {
        let root = std::env::temp_dir().join(format!("ward-jvm-convention-{}", std::process::id()));
        for (dir, plugin) in [("app", "plugins { id(\"x.java-conventions\") }"), ("droid", "plugins { id(\"com.android.library\") }")] {
            fs::create_dir_all(root.join(dir).join("src/main/java")).unwrap();
            fs::write(root.join(dir).join("build.gradle.kts"), plugin).unwrap();
        }
        let (placed, skipped) = (gradle_kotlin_modules(&root), gradle_skipped_modules(&root));
        fs::remove_dir_all(&root).unwrap();
        assert_eq!((placed, skipped), (vec![root.join("app")], Vec::<String>::new()));
    }

    #[test]
    fn a_maven_module_with_its_own_or_the_parents_source_folder_has_java_sources() {
        let root = std::env::temp_dir().join(format!("ward-jvm-folders-{}", std::process::id()));
        let files = [
            ("pom.xml", "<project><modules><module>core</module><module>own</module><module>docs</module></modules><build><sourceDirectory>src</sourceDirectory><testSourceDirectory>${tests}</testSourceDirectory></build></project>"),
            ("core/pom.xml", "<project/>"),
            ("core/src/A.java", ""),
            ("own/pom.xml", "<project><build><sourceDirectory>java</sourceDirectory></build></project>"),
            ("own/java/B.java", ""),
            ("docs/pom.xml", "<project/>"),
        ];
        for (file, text) in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let (maven, skipped) = (maven_java_modules(&root), maven_skipped_modules(&root));
        fs::remove_dir_all(&root).unwrap();
        assert_eq!((maven, skipped), (vec![root.join("core"), root.join("own")], vec!["docs".to_owned()]));
    }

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
