//! A `java.lang` name that Kotlin declares itself is not redundant. The finding of any other one is
//! low, which the fixtures do not count.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::kotlin::syntax_rows::{Options, unnecessary_fully_qualified_type};

fn found(text: &str) -> usize {
    let unit = SourceUnit::new("Names.kt", AnalysisLanguage::Kotlin, text).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    let options = Options { message: String::new(), max: 0, pattern: None, names: Default::default() };
    unnecessary_fully_qualified_type(&tree, &options).len()
}

#[test]
fn a_name_that_kotlin_hides_is_not_reported() {
    assert_eq!(found("fun f(a: java.lang.Long, b: java.lang.String) {}\n"), 0);
}

#[test]
fn a_name_that_kotlin_does_not_declare_is_reported() {
    assert_eq!(found("fun f(a: java.lang.StringBuilder) {}\n"), 1);
}

#[test]
fn an_imported_java_name_is_reported() {
    assert_eq!(found("import java.lang.Long\n\nfun f(a: java.lang.Long) {}\n"), 1);
}
