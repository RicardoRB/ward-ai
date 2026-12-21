//! What the Swift rules say, not only where: each message names what is wrong in Swift terms
//! (#1357). The positions of the same rules are the fixtures' business.

mod common;

use common::{engine, repository, rules};
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

/// The messages of `rule` on `source` held in the file `path`, in report order.
fn messages(rule: &str, path: &str, source: &str) -> Vec<String> {
    assert!(Path::new(&repository()).is_dir());
    let (engine, supports) = engine(CheckRegistry::new(swift_providers(parse_fragment)).expect("registry"));
    let definitions: Vec<_> = rules().into_iter().filter(|r| r.id() == format!("ward:swift/{rule}")).collect();
    assert_eq!(definitions.len(), 1, "{rule}");
    let unit = SourceUnit::new(path, AnalysisLanguage::Swift, source).expect("unit");
    let result = engine.run(&[unit], &supports, &definitions);
    result.findings().iter().map(|finding| finding.message().to_owned()).collect()
}

#[test]
fn a_misplaced_member_names_the_kind_that_should_come_earlier() {
    let found = messages("type-contents-order", "A.swift", "struct A {\n    var a = 0\n    enum E {}\n}\n");
    assert_eq!(found, ["member out of order: nested type should be declared before the instance property above"]);
    let late = messages("type-contents-order", "A.swift", "class A {\n    deinit {}\n    func a() {}\n    func b() {}\n}\n");
    assert_eq!(late, ["member out of order: deinitializer should be declared after the method below"]);
}

#[test]
fn a_file_of_only_extensions_says_it_declares_no_type() {
    let found = messages("file-name", "Helpers.swift", "extension String {}\nextension Int {}\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("declares no type, only extensions of String, Int"), "{found:?}");
    let mixed = messages("file-name", "Helpers.swift", "struct Other {}\nextension Int {}\n");
    assert!(mixed[0].contains("no type it declares at its top level is named like the file"), "{mixed:?}");
}

#[test]
fn a_long_extension_is_called_an_extension() {
    let body = "    // x\n".repeat(300);
    let found = messages("type-body-length", "A.swift", &format!("extension Store {{\n{body}}}\n"));
    assert_eq!(found, ["extension Store body spans 302 lines, the limit is 300"]);
    let class = messages("type-body-length", "A.swift", &format!("class Store {{\n{body}}}\n"));
    assert_eq!(class, ["class Store body spans 302 lines, the limit is 300"]);
}

#[test]
fn the_documentation_rules_speak_of_documentation_comments_and_fields() {
    let source = "/// Adds a and b.\nfunc add(a: Int, b: Int) {}\n";
    let found = messages("javadoc-method", "A.swift", source);
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|m| m.contains("documentation comment") && !m.to_lowercase().contains("javadoc")), "{found:?}");
    assert!(found[0].contains("- Parameter a:"), "{found:?}");
    let summary = messages("summary-javadoc", "A.swift", "/// Loads the value\nfunc load() {}\n");
    assert_eq!(summary.len(), 1);
    assert!(summary[0].contains("documentation comment") && !summary[0].to_lowercase().contains("javadoc"), "{summary:?}");
}

#[test]
fn an_operator_function_needs_no_parameter_tags() {
    let source = "/// Compares.\n///\n/// - Returns: Whether equal.\nfunc == (lhs: P, rhs: P) -> Bool { true }\n";
    assert!(messages("javadoc-method", "A.swift", source).is_empty());
}
