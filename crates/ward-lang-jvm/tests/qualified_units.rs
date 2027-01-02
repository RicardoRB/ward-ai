//! Direct cases of the unnecessary-qualified-type check.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::imports::qualified_type::QualifiedTypeCheck;

fn run(source: &str, members: bool) -> Vec<String> {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    let check = QualifiedTypeCheck::new("type {value}".to_owned(), members.then(|| "member {value}".to_owned()));
    check
        .matches(&tree, &unit)
        .into_iter()
        .map(|found| found.message)
        .collect()
}

#[test]
fn a_type_in_scope_written_with_its_package_is_reported() {
    let source = "package p;\nimport java.util.List;\nclass A { java.util.List<String> a; java.lang.String b; java.util.Map c; p.B d; }";
    assert_eq!(
        run(source, false),
        ["type java.util.List", "type java.lang.String", "type p.B"]
    );
}

#[test]
fn a_member_read_through_its_enclosing_type_is_reported_unless_shadowed() {
    let own = "class A { static int MAX = 1; int m() { return A.MAX; } }";
    assert_eq!(run(own, true), ["member A.MAX"]);
    assert!(run(own, false).is_empty());
    let shadowed = "class A { static int MAX = 1; int m(int MAX) { return A.MAX; } }";
    assert!(run(shadowed, true).is_empty());
    let foreign = "class A { int m() { return B.MAX; } }";
    assert!(run(foreign, true).is_empty());
}
