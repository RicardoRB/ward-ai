//! The dependency analysis of Java and Kotlin files, through one resolver so each language sees the
//! other's declarations: each module's source folders come from its `pom.xml` or
//! Gradle build script (the conventional folders when neither names one), and files link through
//! the types they declare, a test folder seen only from the tests of its own module.

use crate::application::analysis::DependencyAdapters;
use crate::domain::paths;
use crate::infrastructure::project::jvm_modules;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::fs;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_jvm::domain::dependency::{JavaFileSummarizer, JvmDependencyResolver, JvmSourceRoot, KotlinFileSummarizer};

const MAIN_DEFAULT: &str = "src/main/java";
const TEST_DEFAULT: &str = "src/test/java";
const KOTLIN_MAIN: &str = "src/main/kotlin";
const KOTLIN_TEST: &str = "src/test/kotlin";

/// The Java and Kotlin dependency support of a project.
pub struct JvmDependencyAdapters;

impl DependencyAdapters for JvmDependencyAdapters {
    fn configuration_files(&self) -> &'static [&'static str] {
        &["pom.xml", "build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"]
    }

    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport> {
        if !units.iter().any(|unit| matches!(unit.language(), AnalysisLanguage::Java | AnalysisLanguage::Kotlin)) {
            return Vec::new();
        }
        let roots = source_roots(root);
        log::debug!("event=jvm-source-layout roots={}", roots.len());
        let resolver: Arc<JvmDependencyResolver> = Arc::new(JvmDependencyResolver::new(roots));
        vec![
            DependencySupport { language: AnalysisLanguage::Java, summarizer: Arc::new(JavaFileSummarizer), resolver: resolver.clone() },
            DependencySupport { language: AnalysisLanguage::Kotlin, summarizer: Arc::new(KotlinFileSummarizer), resolver },
        ]
    }

    fn layout_digest(&self, root: &Path, units: &[SourceUnit]) -> String {
        if units.iter().any(|unit| matches!(unit.language(), AnalysisLanguage::Java | AnalysisLanguage::Kotlin)) { format!("{:?}", source_roots(root)) } else { String::new() }
    }
}

struct Directories {
    main: String,
    test: String,
    kotlin_main: Vec<String>,
    kotlin_test: Vec<String>,
}

fn pattern(cell: &'static OnceLock<StdBuiltin>, text: &str) -> &'static StdBuiltin {
    cell.get_or_init(|| StdBuiltin::new(text))
}

fn first_group(text: &str, regex: &StdBuiltin) -> Option<String> {
    regex.captures(text).and_then(|found| found.get(1)).map(|group| group.as_str().to_owned())
}

fn gradle_source_set(name: &str) -> String {
    format!(r#"{name}\s*\{{\s*java\s*\{{\s*srcDirs?\s*[(=]?\s*\[?\s*['"]([^'"$]+)['"]"#)
}

fn directories(pom: Option<&str>, gradle: Option<&str>) -> Directories {
    static BUILD: OnceLock<StdBuiltin> = OnceLock::new();
    static MAVEN_MAIN: OnceLock<StdBuiltin> = OnceLock::new();
    static MAVEN_TEST: OnceLock<StdBuiltin> = OnceLock::new();
    static GRADLE_MAIN: OnceLock<StdBuiltin> = OnceLock::new();
    static GRADLE_TEST: OnceLock<StdBuiltin> = OnceLock::new();
    if let Some(pom) = pom {
        let build = first_group(pom, pattern(&BUILD, r"(?s)<build>(.*?)</build>")).unwrap_or_default();
        let main = first_group(&build, pattern(&MAVEN_MAIN, r"<sourceDirectory>\s*([^<$]+?)\s*</sourceDirectory>"));
        let test = first_group(&build, pattern(&MAVEN_TEST, r"<testSourceDirectory>\s*([^<$]+?)\s*</testSourceDirectory>"));
        return with_kotlin(main, test, maven_kotlin(&build));
    }
    if let Some(script) = gradle {
        let main = first_group(script, pattern(&GRADLE_MAIN, &gradle_source_set("main")));
        let test = first_group(script, pattern(&GRADLE_TEST, &gradle_source_set("test")));
        return with_kotlin(main, test, gradle_kotlin(script));
    }
    with_kotlin(None, None, Vec::new())
}

fn with_kotlin(main: Option<String>, test: Option<String>, extra: Vec<(String, bool)>) -> Directories {
    let mut kotlin_main = vec![KOTLIN_MAIN.to_owned()];
    let mut kotlin_test = vec![KOTLIN_TEST.to_owned()];
    for (dir, is_test) in extra {
        if is_test { kotlin_test.push(dir) } else { kotlin_main.push(dir) }
    }
    Directories { main: main.unwrap_or_else(|| MAIN_DEFAULT.to_owned()), test: test.unwrap_or_else(|| TEST_DEFAULT.to_owned()), kotlin_main, kotlin_test }
}

/// The `<sourceDir>`s of every `<sourceDirs>`; one under `src/test` holds tests.
fn maven_kotlin(build: &str) -> Vec<(String, bool)> {
    static LISTS: OnceLock<StdBuiltin> = OnceLock::new();
    static DIR: OnceLock<StdBuiltin> = OnceLock::new();
    let dir = pattern(&DIR, r"<sourceDir>\s*([^<$]+?)\s*</sourceDir>");
    pattern(&LISTS, r"(?s)<sourceDirs>(.*?)</sourceDirs>")
        .captures_iter(build)
        .flat_map(|list| dir.captures_iter(list.get(1).map_or("", |group| group.as_str())).map(|found| found[1].to_owned()).collect::<Vec<_>>())
        .map(|path| {
            let test = path.starts_with("src/test");
            (path, test)
        })
        .collect()
}

/// The `kotlin { srcDir(…) }` folders of the `main` and `test` source sets.
fn gradle_kotlin(script: &str) -> Vec<(String, bool)> {
    static KOTLIN: OnceLock<StdBuiltin> = OnceLock::new();
    let regex = pattern(&KOTLIN, r#"(main|test)\s*\{\s*(?:java\s*\{[^}]*\}\s*)?kotlin\s*\{\s*srcDirs?\s*[(=]?\s*\[?\s*['"]([^'"$]+)['"]"#);
    regex.captures_iter(script).map(|found| (found[2].to_owned(), &found[1] == "test")).collect()
}

fn relative(root: &Path, path: &Path) -> String {
    let normal = paths::normalize(path);
    normal.strip_prefix(root).unwrap_or(&normal).to_string_lossy().replace('\\', "/")
}

/// The source folders of every module of the project at `root`.
fn source_roots(root: &Path) -> Vec<JvmSourceRoot> {
    let root = paths::normalize(root);
    let mut roots = Vec::new();
    for module in jvm_modules(&root) {
        let pom = fs::read_to_string(module.join("pom.xml")).ok();
        let gradle = ["build.gradle.kts", "build.gradle"].iter().map(|file| module.join(file)).find(|path| path.is_file()).and_then(|path| fs::read_to_string(path).ok());
        let dirs = directories(pom.as_deref(), gradle.as_deref());
        let id = relative(&root, &module);
        let mut add = |dir: &str, test: bool| roots.push(JvmSourceRoot { directory: relative(&root, &module.join(dir)), module: id.clone(), test });
        add(&dirs.main, false);
        add(&dirs.test, true);
        dirs.kotlin_main.iter().for_each(|dir| add(dir, false));
        dirs.kotlin_test.iter().for_each(|dir| add(dir, true));
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_files_name_the_source_folders_and_kotlin_adds_its_own() {
        let pom = "<project><build><sourceDirectory>src/java</sourceDirectory><plugins><sourceDirs><sourceDir>src/gen/kotlin</sourceDir><sourceDir>src/test/extra</sourceDir></sourceDirs></plugins></build></project>";
        let dirs = directories(Some(pom), None);
        assert_eq!((dirs.main.as_str(), dirs.test.as_str()), ("src/java", TEST_DEFAULT));
        assert_eq!(dirs.kotlin_main, [KOTLIN_MAIN, "src/gen/kotlin"]);
        assert_eq!(dirs.kotlin_test, [KOTLIN_TEST, "src/test/extra"]);
        let script = "sourceSets {\n  main { java { srcDirs = ['src/j'] } }\n  test { kotlin { srcDir(\"src/kt-test\") } }\n}";
        let dirs = directories(None, Some(script));
        assert_eq!((dirs.main.as_str(), dirs.kotlin_test.as_slice()), ("src/j", [KOTLIN_TEST.to_owned(), "src/kt-test".to_owned()].as_slice()));
        assert_eq!(directories(None, None).main, MAIN_DEFAULT);
    }

    #[test]
    fn java_and_kotlin_share_one_resolver_and_other_projects_have_no_support() {
        let unit = SourceUnit::new("a.py", AnalysisLanguage::Python, "x = 1").unwrap();
        assert!(JvmDependencyAdapters.for_project(Path::new("/nowhere"), &[unit]).is_empty());
        let unit = SourceUnit::new("src/main/kotlin/A.kt", AnalysisLanguage::Kotlin, "class A").unwrap();
        let support = JvmDependencyAdapters.for_project(Path::new("/nowhere"), &[unit]);
        assert_eq!(support.iter().map(|s| s.language).collect::<Vec<_>>(), [AnalysisLanguage::Java, AnalysisLanguage::Kotlin]);
        assert!(Arc::ptr_eq(&support[0].resolver, &support[1].resolver));
        assert_eq!(source_roots(Path::new("/nowhere")).len(), 4);
    }
}
