//! A Java rule with `test-code = "skip"` reports production code and not test sources (#1375).
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, RuleEngine, RuleFile};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::infrastructure::support::java_support;

/// The files that a rule about `return` statements, with `extra` in its body, reports.
fn reported(extra: &str) -> Vec<String> {
    let text = format!(
        "[[rules]]\nid = \"ward:java/example\"\nlanguage = \"java\"\ncapability = \"SYNTAX\"\nseverity = \"error\"\ncategory = \"correctness\"\npresets = []\nbody = '''\ncheck = \"forbidden-node\"\nkinds = [\"statement\"]\nshape = [\"(statement 'return' ..)\"]\n{extra}message = \"m\"\n'''\n"
    );
    let rules = RuleFile::read("example.toml", &text).expect("valid rule file");
    let units: Vec<SourceUnit> = ["src/main/java/A.java", "src/main/java/ATest.java", "src/test/java/Helper.java"]
        .iter()
        .map(|path| SourceUnit::new(*path, AnalysisLanguage::Java, "class A {\n  int one() {\n    return 1;\n  }\n}\n").expect("unit"))
        .collect();
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let result = engine.run(&units, &[java_support(Arc::new(JavaFrontend))], &rules);
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    let mut files: Vec<String> = result.findings().iter().filter_map(|finding| finding.file().map(str::to_owned)).collect();
    files.sort();
    files
}

#[test]
fn a_java_rule_reports_test_sources_unless_it_leaves_them_out() {
    assert_eq!(reported(""), ["src/main/java/A.java", "src/main/java/ATest.java", "src/test/java/Helper.java"]);
    assert_eq!(reported("test-code = \"skip\"\n"), ["src/main/java/A.java"]);
}
