//! No bundled project rule of TypeScript or JavaScript asks for the syntax trees of the project:
//! each reads the summary of each file that the engine keeps, in a preset or not. A rule that
//! selects files by their path would have to read the trees.

#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_rules.rs"]
mod rule_fixtures_rules;

use rule_fixtures_rules::{read_rules, rule_paths};
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher};
use ward_analysis_engine::domain::rule::RuleMatcher;
use ward_lang_node::application::NODE_RULE_FILES;
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::infrastructure::fragment::parse_fragment;
use ward_lang_node::infrastructure::matcher::NodeRuleMatcher;

#[test]
fn no_bundled_project_rule_asks_for_the_trees() {
    let registry = CheckRegistry::new(node_providers(parse_fragment)).expect("registry");
    let matcher = NodeRuleMatcher::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
    let files = rule_paths(&resources, NODE_RULE_FILES.iter().map(|(name, _)| *name));
    let node = |language: &AnalysisLanguage| matches!(language, AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript);
    let mut project_rules = 0;
    for rule in read_rules(&files).into_iter().filter(|rule| rule.languages().iter().any(node)) {
        // a rule whose check needs another provider, such as a taint rule, is no project rule
        let Ok(compiled) = matcher.compile(&rule) else { continue };
        if compiled.is_project() {
            project_rules += 1;
            assert!(compiled.summaries().is_some(), "{} asks for the trees of the project", rule.id());
        }
    }
    assert!(project_rules >= 40, "{project_rules} project rules");
}
