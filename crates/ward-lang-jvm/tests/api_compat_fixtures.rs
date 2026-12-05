//! Every `api-compat/java/<fixture>` and `api-compat/kotlin/<fixture>` pair (`baseline`,
//! `revision`) gives the changes of its `expected.txt`: one `path:line:column api-compat:kind message` line per change, in order.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::api::{ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::api::{JavaApiSurfaceReader, JdkClasses, KotlinApiSurfaceReader};
use ward_native_gates::domain::api_compat::compare;

/// One language of the fixtures: its folder, file extension, reader and frontend.
struct Language {
    folder: &'static str,
    extension: &'static str,
    language: AnalysisLanguage,
    reader: &'static dyn ApiSurfaceReader,
    frontend: &'static dyn LanguageFrontend,
}

const JAVA: Language = Language {
    folder: "java",
    extension: "java",
    language: AnalysisLanguage::Java,
    reader: &JavaApiSurfaceReader,
    frontend: &JavaFrontend,
};

const KOTLIN: Language = Language {
    folder: "kotlin",
    extension: "kt",
    language: AnalysisLanguage::Kotlin,
    reader: &KotlinApiSurfaceReader,
    frontend: &KotlinFrontend,
};

fn fixtures(language: &Language) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-cli/src/test/resources/api-compat")
        .join(language.folder)
}

fn files(dir: &Path, extension: &str, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("fixture folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, extension, found);
        } else if path.extension().is_some_and(|e| e == extension) {
            found.push(path);
        }
    }
}

fn read(language: &Language, side: &Path) -> Vec<ApiType> {
    let mut paths = Vec::new();
    files(side, language.extension, &mut paths);
    paths.sort();
    let units: Vec<SourceUnit> = paths
        .iter()
        .map(|path| {
            let relative = path.strip_prefix(side).expect("inside the side");
            let text = fs::read_to_string(path).expect("source");
            SourceUnit::new(
                relative.to_string_lossy().replace('\\', "/"),
                language.language,
                text,
            )
            .expect("unit")
        })
        .collect();
    let jdk = JdkClasses::bundled();
    language
        .reader
        .read(&units, language.frontend, &|name| jdk.exists(name))
        .expect("readable")
}

#[test]
fn every_java_fixture_matches_its_expected_changes() {
    check(&JAVA);
}

#[test]
fn every_kotlin_fixture_matches_its_expected_changes() {
    check(&KOTLIN);
}

fn check(language: &Language) {
    let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures(language))
        .expect("fixtures")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty());
    for dir in dirs {
        let changes = compare(
            &read(language, &dir.join("baseline")),
            &read(language, &dir.join("revision")),
            &|_| true,
        );
        let actual: Vec<String> = changes
            .iter()
            .map(|c| {
                let at = &c.location;
                format!(
                    "{}:{}:{} api-compat:{} {}",
                    at.path,
                    at.line,
                    at.column,
                    c.kind,
                    c.message()
                )
            })
            .collect();
        let expected = fs::read_to_string(dir.join("expected.txt")).expect("expected.txt");
        let expected: Vec<&str> = expected.lines().collect();
        assert_eq!(actual, expected, "fixture {}", dir.display());
    }
}
