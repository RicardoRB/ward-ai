//! Every `api-compat/java/<fixture>` pair (`baseline`, `revision`) gives the changes of its
//! `expected.txt`: one `path:line:column api-compat:kind message` line per change, in order.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::api::{ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::api::{JavaApiSurfaceReader, JdkClasses};
use ward_native_gates::domain::api_compat::compare;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-cli/src/test/resources/api-compat/java")
}

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("fixture folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|e| e == "java") {
            found.push(path);
        }
    }
}

fn read(side: &Path) -> Vec<ApiType> {
    let mut paths = Vec::new();
    files(side, &mut paths);
    paths.sort();
    let units: Vec<SourceUnit> = paths
        .iter()
        .map(|path| {
            let relative = path.strip_prefix(side).expect("inside the side");
            let text = fs::read_to_string(path).expect("source");
            SourceUnit::new(
                relative.to_string_lossy().replace('\\', "/"),
                AnalysisLanguage::Java,
                text,
            )
            .expect("unit")
        })
        .collect();
    let jdk = JdkClasses::bundled();
    JavaApiSurfaceReader
        .read(&units, &JavaFrontend, &|name| jdk.exists(name))
        .expect("readable")
}

#[test]
fn every_fixture_matches_its_expected_changes() {
    let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures())
        .expect("fixtures")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty());
    for dir in dirs {
        let changes = compare(
            &read(&dir.join("baseline")),
            &read(&dir.join("revision")),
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
