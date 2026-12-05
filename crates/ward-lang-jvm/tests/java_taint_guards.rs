//! The taint rules over small sources: a method that checks its argument against an allow-list
//! vouches for its callers only when every path that returns passes the check, and the getters of
//! a bound type are sources only for the annotation that binds it.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine, RuleFile,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::flow::JavaControlFlow;

fn rule(file: &str, id: &str) -> RuleDefinition {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-lang-jvm/src/main/resources/rules/java")
        .join(file);
    let text = fs::read_to_string(&path).expect("rule file");
    RuleFile::read(&path.display().to_string(), &text)
        .expect("valid rule file")
        .into_iter()
        .find(|rule| rule.id() == id)
        .expect("the rule")
}

fn lines(rule: &RuleDefinition, source: &str) -> Vec<usize> {
    let registry = CheckRegistry::new(java_providers()).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let frontend = Arc::new(JavaFrontend) as Arc<dyn LanguageFrontend>;
    let support = FrontendSupport::new(AnalysisLanguage::Java, frontend)
        .with_flow(Arc::new(JavaControlFlow))
        .with_capabilities([RuleCapability::Taint]);
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, source).expect("unit");
    let result = engine.run(&[unit], &[support], std::slice::from_ref(rule));
    assert!(result.execution_errors().is_empty());
    result.findings().iter().filter_map(|f| f.line()).collect()
}

fn ssrf(body: &str) -> Vec<usize> {
    let source = format!(
        "import java.util.Set;\nimport javax.servlet.http.HttpServletRequest;\nimport org.springframework.web.client.RestTemplate;\nclass A {{\n  private static final Set<String> OK = Set.of(\"a\");\n{body}\n}}\n"
    );
    lines(
        &rule(
            "security-injection.toml",
            "ward:java/server-side-request-forgery",
        ),
        &source,
    )
}

const CALLER: &str = "  Object go(HttpServletRequest request, RestTemplate rest) {\n    String p = request.getParameter(\"p\");\n    check(p);\n    return rest.getForObject(\"https://h/\" + p, String.class);\n  }";

#[test]
fn a_method_that_throws_unless_the_value_is_listed_vouches_for_its_callers() {
    let check = "  void check(String p) {\n    if (!OK.contains(p)) {\n      throw new IllegalArgumentException();\n    }\n  }";
    assert!(ssrf(&format!("{check}\n{CALLER}")).is_empty());
}

#[test]
fn a_method_that_can_return_around_the_check_does_not_vouch() {
    let check = "  void check(String p) {\n    if (p == null) {\n      return;\n    }\n    if (!OK.contains(p)) {\n      throw new IllegalArgumentException();\n    }\n  }";
    assert_eq!(ssrf(&format!("{check}\n{CALLER}")), vec![17]);
}

#[test]
fn a_method_that_assigns_the_parameter_again_does_not_vouch() {
    let check = "  void check(String p) {\n    if (!OK.contains(p)) {\n      throw new IllegalArgumentException();\n    }\n    p = p + \"x\";\n  }";
    assert_eq!(ssrf(&format!("{check}\n{CALLER}")), vec![15]);
}

#[test]
fn a_call_with_another_arity_is_not_the_checking_method() {
    let check = "  void check(String p, int n) {\n    if (!OK.contains(p)) {\n      throw new IllegalArgumentException();\n    }\n  }";
    let caller = CALLER.replace("check(p);", "check(p, 1);");
    assert!(ssrf(&format!("{check}\n{caller}")).is_empty());
    let other = CALLER.replace("check(p);", "check(p, 1, 2);");
    assert_eq!(ssrf(&format!("{check}\n{other}")), vec![14]);
}

#[test]
fn the_getters_of_a_bound_type_are_sources_for_its_annotation_only() {
    let path = rule("security.toml", "ward:java/path-injection");
    let source = |annotation: &str| {
        format!(
            "import java.io.File;\nimport org.springframework.web.bind.annotation.ModelAttribute;\nclass A {{\n  void edit({annotation} Draft draft) {{}}\n  File open(Draft d) {{\n    return new File(d.getDirectory());\n  }}\n}}\n"
        )
    };
    let possible = ward_analysis_engine::domain::rule::apply_options(
        &path,
        &[(
            "min-confidence".to_owned(),
            ward_analysis_engine::domain::rule::OptionValue::Text("possible".to_owned()),
        )],
    )
    .expect("options");
    assert_eq!(lines(&possible, &source("@ModelAttribute")), vec![6]);
    assert!(lines(&possible, &source("@Deprecated")).is_empty());
    assert!(lines(&path, &source("@ModelAttribute")).is_empty());
}
