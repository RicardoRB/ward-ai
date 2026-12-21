//! The built-in patterns written as literals in the sources of a crate that compile with `JavaRegex`
//! (#1237): a pattern that does not compile matches nothing, so only a test notices it. The language
//! crates whose patterns use the Java dialect include this file with `#[path]`.
use std::path::Path;
use ward_analysis_engine::domain::regex::{JavaRegex, literal_arguments};
use ward_analysis_engine::infrastructure::sources::rust_sources;

/// Asserts that the sources below `<manifest dir>/src` hold a literal after one of `constructors`
/// and that every such literal compiles as a Java pattern.
pub fn assert_java_patterns_compile(manifest_dir: &str, constructors: &[&str]) {
    let texts = rust_sources(&Path::new(manifest_dir).join("src")).expect("readable sources");
    let patterns: Vec<String> = texts
        .iter()
        .flat_map(|text| constructors.iter().flat_map(move |constructor| literal_arguments(text, constructor)))
        .collect();
    assert!(!patterns.is_empty(), "no built-in pattern was found");
    let broken: Vec<&String> = patterns.iter().filter(|pattern| JavaRegex::new(pattern).is_err()).collect();
    assert!(broken.is_empty(), "patterns that do not compile: {broken:?}");
}
