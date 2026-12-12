//! The suppressions that need a parsed tree: the domain unit tests cannot reach the frontend.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{FindingSuppression, LanguageFrontend};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::suppression::RustSuppression;

fn hidden(path: &str, rule: &str, source: &str) -> bool {
    let unit = SourceUnit::new(path, AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    RustSuppression.read(&unit, &tree).hides(rule, &tree.span)
}

#[test]
fn printing_is_the_job_of_a_build_script_an_example_a_binary_and_a_tests_module() {
    let print = "ward:rust/print-stdout";
    assert!(hidden("build.rs", print, "fn main() {}"));
    assert!(hidden("crates/x/examples/run.rs", print, "fn main() {}"));
    assert!(hidden("src/bin/tool.rs", print, "fn main() {}"));
    assert!(!hidden("src/lib.rs", print, "fn f() {}"));
    assert!(!hidden("build.rs", "ward:rust/unwrap-used", "fn main() {}"));
    assert!(hidden("src/lib.rs", "ward:rust/wildcard-imports", "pub(crate) mod tests { use super::*; }"));
    assert!(!hidden("src/lib.rs", "ward:rust/wildcard-imports", "pub(crate) mod other { use super::*; }"));
}
