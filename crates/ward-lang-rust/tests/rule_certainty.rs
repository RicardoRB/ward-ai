//! A `forbidden-node` body may name the certainty of its findings; a rule that guesses reports `low`.
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{RuleBody, forbidden_node};
use ward_analysis_engine::domain::check::{ModifierTable, RuleCheck};
use ward_frontend::infrastructure::rust::RustFrontend;

fn certainty(body: &str) -> Vec<Certainty> {
    let body = RuleBody::parse(body).expect("body");
    let check = forbidden_node(&body, ModifierTable::none()).expect("check");
    let unit = SourceUnit::new("m.rs", AnalysisLanguage::Rust, "fn f() { let x = 1; }").expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    check.matches(&tree, &unit).iter().map(|hit| hit.certainty).collect()
}

const BODY: &str = "check = \"forbidden-node\"\nkinds = [\"letStatement\"]\nmessage = \"m\"\n";

#[test]
fn a_body_reports_high_certainty_unless_it_names_low() {
    assert_eq!(certainty(BODY), [Certainty::High]);
    assert_eq!(certainty(&format!("{BODY}certainty = \"low\"\n")), [Certainty::Low]);
}

#[test]
fn an_unknown_certainty_is_rejected() {
    let body = RuleBody::parse(&format!("{BODY}certainty = \"maybe\"\n")).expect("body");
    assert!(forbidden_node(&body, ModifierTable::none()).is_err());
}
