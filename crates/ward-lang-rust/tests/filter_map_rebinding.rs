//! `filter-map-bool-then` on a name that is bound again from itself many times: the excuse follows no name, so its
//! time grows with the file alone.
use std::time::{Duration, Instant};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckProvider, RuleBody};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::application::checks::RustCheckProvider;

const REBINDINGS: usize = 40;
const LIMIT: Duration = Duration::from_secs(10);

#[test]
fn a_name_bound_again_from_itself_takes_no_time_to_excuse() {
    let mut source = "fn f(it: Custom) {\n".to_owned();
    source.push_str(&"    let it = it.filter(keep);\n".repeat(REBINDINGS));
    source.push_str("    let _ = it.filter_map(|v| (v > 1).then_some(v));\n}\n");
    let body = RuleBody::parse("check = \"rust-filter-map-bool-then\"\nkinds = [\"expression\"]\nshape = [\"(expression _ '.' #filter_map '(' (callParams ..) ')')\"]\nmessage = \"m\"\n").expect("body");
    let factory = RustCheckProvider.checks().remove("rust-filter-map-bool-then").expect("the check is registered");
    let BuiltCheck::Unit(check) = factory.create(&body).expect("check") else { panic!("a unit check") };
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, &source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let started = Instant::now();
    assert!(!check.matches(&tree, &unit).is_empty());
    assert!(started.elapsed() < LIMIT, "{:?}", started.elapsed());
}
