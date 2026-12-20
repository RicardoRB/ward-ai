//! Every built-in pattern written as a literal in the sources of this crate compiles (#1237): a
//! pattern that does not compile matches nothing, so only a test notices it.
use std::path::Path;
use ward_analysis_engine::infrastructure::sources::built_in_pattern_report_in;

#[test]
fn every_built_in_pattern_compiles() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (found, broken) = built_in_pattern_report_in(&sources, &["StdBuiltin::new", "ascii"]).expect("readable sources");
    assert!(found > 0, "no built-in pattern was found");
    assert!(broken.is_empty(), "patterns that do not compile: {broken:?}");
}
