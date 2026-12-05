//! Deep or long Swift input parses or gets one syntax finding; it never overflows the stack.

use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::swift::SwiftFrontend;

fn parse(text: &str) -> usize {
    let unit = SourceUnit::new("m.swift", AnalysisLanguage::Swift, text).unwrap();
    SwiftFrontend.parse(&unit).diagnostics.len()
}

#[test]
fn a_very_long_string_literal_parses() {
    let text = format!("let s = \"{}\"\n", "a".repeat(1_000_000));
    assert_eq!(parse(&text), 0);
}

#[test]
fn a_long_chain_of_additions_parses() {
    let text = format!("let s = 1{}\n", " + 1".repeat(10_000));
    let start = Instant::now();
    assert_eq!(parse(&text), 0);
    eprintln!("additions: {:?}", start.elapsed());
}

#[test]
fn many_statements_parse() {
    let text = format!("func f() {{\n{}}}\n", "x = 1\n".repeat(6_000));
    let start = Instant::now();
    assert_eq!(parse(&text), 0);
    eprintln!("statements: {:?}", start.elapsed());
}

#[test]
fn deep_parentheses_give_one_finding_or_a_tree() {
    let text = format!("let s = {}1{}\n", "(".repeat(100_000), ")".repeat(100_000));
    assert!(parse(&text) <= 1);
}
