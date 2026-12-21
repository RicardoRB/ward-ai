//! Runs one registered Rust check on a snippet and lists where it reports.
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckProvider, RuleBody};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::application::checks::RustCheckProvider;

/// The `line:column` of each match of `check` on `source`, in report order.
pub fn reported(check: &str, source: &str) -> Vec<String> {
    matches(check, source).into_iter().map(|(at, _)| at).collect()
}

/// The `line:column` of each match of `check` on `source` that is reported with high certainty.
pub fn sure(check: &str, source: &str) -> Vec<String> {
    matches(check, source).into_iter().filter(|(_, certainty)| *certainty == Certainty::High).map(|(at, _)| at).collect()
}

/// The `line:column` of each match of `check` on `source` that is reported with low certainty.
pub fn unsure(check: &str, source: &str) -> Vec<String> {
    matches(check, source).into_iter().filter(|(_, certainty)| *certainty == Certainty::Low).map(|(at, _)| at).collect()
}

fn matches(check: &str, source: &str) -> Vec<(String, Certainty)> {
    let body = RuleBody::parse(&format!("check = \"{check}\"\nmessage = \"m\"\n")).expect("body");
    let factory = RustCheckProvider.checks().remove(check).expect("the check is registered");
    let BuiltCheck::Unit(built) = factory.create(&body).expect("check") else { panic!("a unit check") };
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    built
        .matches(&tree, &unit)
        .into_iter()
        .map(|found| {
            let span = found.span.expect("a span");
            (format!("{}:{}", span.start_line(), span.start_column()), found.certainty)
        })
        .collect()
}
