//! Every implemented Java rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/java/<rule>/`) through the shared run of `fixtures` and reports exactly the
//! positions of `expected.txt`. A rule whose check is not registered yet is counted as pending, not
//! failed; the summary names the families, so a check that lands moves its rules from pending to
//! passing. `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

mod fixtures;
#[path = "fixtures/run.rs"]
mod fixture_run;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures.rs"]
mod rule_fixtures;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_case.rs"]
mod rule_fixtures_case;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_name.rs"]
mod rule_fixtures_name;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_sweep.rs"]
mod rule_fixtures_sweep;

use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::domain::rule::RuleCapability;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::flow::JavaControlFlow;
use ward_lang_jvm::domain::scopes::JavaScopes;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::builtins::JavaBuiltins;
use ward_lang_jvm::infrastructure::types::JdkImage;

/// The native facts of the JDK that runs the test, for a unit alone.
fn native_facts(unit: &SourceUnit) -> Arc<dyn TypeFacts> {
    let tree = JavaFrontend.parse(unit).tree;
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let trees = BTreeMap::from([(unit.path().to_owned(), tree)]);
    Arc::new(JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new()))
}

/// The whole-run checks (unused-definition, cyclic-import) are registered by the shared provider,
/// but the Java slice runs and measures them with its own vocabulary later. duplicate-code runs
/// through `run_duplicates`, over the one fixture unit, as the 0.12.x fixture test did.
const UNPORTED: [&str; 2] = ["unused-definition", "cyclic-import"];

fn java() -> fixtures::Language {
    fixtures::Language {
        language: AnalysisLanguage::Java,
        extension: "java",
        modifiers: "java.toml",
        frontend: Arc::new(JavaFrontend) as Arc<dyn LanguageFrontend>,
        files: |name| !name.contains("/kotlin/") && !name.starts_with("rules/modifiers/"),
        providers: java_providers,
        scopes: Some(Arc::new(JavaScopes::new(Arc::new(JavaBuiltins)))),
        flow: Some(Arc::new(JavaControlFlow)),
        capabilities: &[RuleCapability::Taint, RuleCapability::Dataflow, RuleCapability::Cfg],
    }
}

fn reading() -> fixture_run::Reading {
    fixture_run::Reading {
        native: Some(native_facts),
        unported: &UNPORTED,
        whole_unit_views: true,
        low_of_types_only: true,
        native_by_default: true,
    }
}

#[test]
fn every_implemented_java_rule_matches_its_fixtures() {
    fixture_run::run(&java(), &reading());
}
