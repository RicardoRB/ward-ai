//! Every built-in pattern written as a literal in the sources of this crate compiles (#1237): a
//! pattern that does not compile matches nothing, so only a test notices it.
#[path = "../../ward-analysis-engine/tests/support/builtin_patterns.rs"]
mod builtin_patterns;

#[test]
fn every_built_in_pattern_compiles() {
    builtin_patterns::assert_java_patterns_compile(env!("CARGO_MANIFEST_DIR"), &["Builtin::new", "regex", "pattern"]);
}
