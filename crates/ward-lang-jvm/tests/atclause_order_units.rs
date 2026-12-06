//! `atclause-order` reads its `tag-order` as written: a list that was sorted would put `@deprecated`
//! before `@since` and report the Javadoc that follows the documented order.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, RuleEngine, RuleFile};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::infrastructure::support::java_support;

fn found(source: &str) -> Vec<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-lang-jvm/src/main/resources/rules/java/javadoc.toml");
    let rules = RuleFile::read("javadoc.toml", &fs::read_to_string(file).expect("rules")).expect("rule file");
    let rule = rules.into_iter().find(|rule| rule.id() == "ward:java/atclause-order").expect("rule");
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let units = [SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit")];
    let result = engine.run(&units, &[java_support(Arc::new(JavaFrontend))], &[rule]);
    assert!(result.execution_errors().is_empty() && result.not_run().is_empty());
    result.findings().iter().map(|f| format!("{}:{}", f.line().unwrap_or(0), f.column().unwrap_or(0))).collect()
}

#[test]
fn since_before_deprecated_follows_the_order_and_the_reverse_does_not() {
    let documented = |first: &str, second: &str| {
        format!("class A {{\n  /**\n   * Text.\n   *\n   * {first} 1\n   * {second} gone\n   */\n  @Deprecated\n  int f;\n}}\n")
    };
    assert!(found(&documented("@since", "@deprecated")).is_empty());
    assert_eq!(found(&documented("@deprecated", "@since")), ["6:6"]);
}
