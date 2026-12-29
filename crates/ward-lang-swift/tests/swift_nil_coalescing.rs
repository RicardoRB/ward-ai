//! Where `ward:swift/redundant-nil-coalescing` looks for the declaration that types an operand.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_lang_swift::domain::checks::nil_coalescing::RedundantNilCoalescing;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

/// The lines the rule reports in `source`.
fn reported(source: &str) -> Vec<usize> {
    let root = parse_fragment(source).expect("the source parses");
    let unit = SourceUnit::new("Sample.swift".to_owned(), AnalysisLanguage::Swift, source).expect("unit");
    let check = RedundantNilCoalescing { message: "redundant".to_owned() };
    check.matches(&root, &unit).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

#[test]
fn a_property_types_the_reads_in_an_extension_of_its_type() {
    let source = "struct User { var nick: String? }\nextension User {\n    func a() { _ = self.nick ?? nil }\n    func b() { _ = nick ?? nil }\n}\n";
    assert_eq!(reported(source), vec![3, 4]);
}

#[test]
fn a_property_of_another_type_types_nothing() {
    let source = "struct User { var nick: String? }\nstruct Team {\n    func a() { _ = self.nick ?? nil }\n    func b() { _ = nick ?? nil }\n}\n";
    assert!(reported(source).is_empty());
}

#[test]
fn a_parameter_types_only_the_reads_of_its_function() {
    let source = "func a(nick: String?) { _ = nick ?? nil }\nfunc b() { _ = nick ?? nil }\n";
    assert_eq!(reported(source), vec![1]);
}
