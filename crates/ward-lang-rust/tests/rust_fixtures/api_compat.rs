//! Every `api-compat/rust/<fixture>` pair (`baseline`, `revision`) gives the changes of its
//! `expected.txt`: one `path:line:column api-compat:kind message` line per change, in order.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::api::{ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::api::RustApiSurfaceReader;
#[path = "../../../ward-native-gates/tests/support/api_fixtures.rs"]
mod api_fixtures;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/api-compat/rust")
}

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("fixture folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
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
            let relative = path.strip_prefix(side).expect("inside the side").to_string_lossy().replace('\\', "/");
            SourceUnit::new(relative, AnalysisLanguage::Rust, fs::read_to_string(path).expect("source")).expect("unit")
        })
        .collect();
    RustApiSurfaceReader.read(&units, &RustFrontend, &|_| false).expect("readable")
}

#[test]
fn every_rust_fixture_matches_its_expected_changes() {
    assert!(api_fixtures::check_fixtures(&fixtures(), read) > 10);
}

#[test]
fn a_broken_file_is_named_and_private_modules_hide_their_items() {
    let unit = |path: &str, text: &str| SourceUnit::new(path, AnalysisLanguage::Rust, text).expect("unit");
    let broken = RustApiSurfaceReader.read(&[unit("src/lib.rs", "pub fn f( {")], &RustFrontend, &|_| false);
    assert!(matches!(broken, Err(ref found) if found.path == "src/lib.rs" && found.message.starts_with("syntax error")));
    let units = [
        unit("src/lib.rs", "mod inner;\npub mod outer { pub struct Shown; pub use super::inner::Hidden as Again; }\n"),
        unit("src/inner.rs", "pub struct Hidden;\nimpl Hidden { pub const MAX: u8 = 1; pub fn new() -> Self { Hidden } fn own(&self) {} }\n"),
        unit("src/main.rs", "pub struct Binary;"),
    ];
    let types = RustApiSurfaceReader.read(&units, &RustFrontend, &|_| false).expect("readable");
    let names: Vec<&str> = types.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["crate.outer.Again", "crate.outer.Shown"]);
    let members: Vec<String> = types[0].members.iter().map(|m| m.name.clone()).collect();
    assert_eq!(members, ["MAX", "new"]);
}
