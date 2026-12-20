//! The scope dump of every Java fixture equals the committed golden of the Java `ScopeDump`.

mod golden_dump;

use golden_dump::every_fixture_gives_its_golden;
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::scopes::JavaScopes;

fn scopes_of(source: &str) -> String {
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).unwrap();
    let tree = JavaFrontend.parse(&unit).tree;
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    dump(&JavaScopes::new(none).analyze(&unit, &tree))
}

#[test]
fn every_fixture_gives_the_java_dump() {
    every_fixture_gives_its_golden("lang-jvm/scopes/java", ".java", ".scopes", scopes_of);
}
