//! Every built-in pattern written as a literal in the sources of this crate compiles (#1237): a
//! pattern that does not compile matches nothing, so only a test notices it.
use std::path::Path;
use ward_analysis_engine::domain::regex::{JavaRegex, literal_arguments};

fn sources(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("a readable source folder") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(std::fs::read_to_string(&path).expect("a readable source file"));
        }
    }
}

#[test]
fn every_built_in_pattern_compiles() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let patterns: Vec<String> = files
        .iter()
        .flat_map(|text| {
            ["Builtin::new", "regex", "pattern"]
                .into_iter()
                .flat_map(move |constructor| literal_arguments(text, constructor))
        })
        .collect();
    assert!(!patterns.is_empty(), "no built-in pattern was found");
    let broken: Vec<&String> = patterns.iter().filter(|pattern| JavaRegex::new(pattern).is_err()).collect();
    assert!(broken.is_empty(), "patterns that do not compile: {broken:?}");
}
