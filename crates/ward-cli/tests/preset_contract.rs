//! Contracts of the presets over the whole bundled catalog (#698): no preset enables two rules that
//! contradict each other (#685, #695), a rule written for a platform is not shipped for a language
//! that runs on every platform without an Android type or injector gating it (#686, #940), and a
//! removed rule id is unknown like any other missing id.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::selection::{RuleConfigFile, RuleConflict, RuleSet, bundled_conflicts, parse_conflicts};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_cli::infrastructure::analysis::bundled_catalog;

const PLATFORM_FREE: [AnalysisLanguage; 2] = [AnalysisLanguage::Java, AnalysisLanguage::Kotlin];

fn shipped() -> Vec<RuleDefinition> {
    let (rules, errors) = bundled_catalog();
    assert!(errors.is_empty(), "{errors:?}");
    rules
}

#[test]
fn no_preset_enables_two_contradictory_rules() {
    let catalog = shipped();
    let rules: BTreeMap<&str, &RuleDefinition> = catalog.iter().map(|rule| (rule.id(), rule)).collect();
    // The committed pairs of resources/rule-conflicts.txt, plus every `X` / `no-X` pair of the catalog.
    let mut pairs: Vec<(String, String)> = bundled_conflicts().iter().map(|pair| (pair.first.clone(), pair.second.clone())).collect();
    for id in rules.keys().filter(|id| id.contains("/no-")) {
        let positive = id.replacen("/no-", "/", 1);
        if rules.contains_key(positive.as_str()) {
            pairs.push((positive, (*id).to_owned()));
        }
    }
    let mut conflicts = Vec::new();
    for preset in [RulePreset::Standard, RulePreset::Strict, RulePreset::Agent] {
        for (first, second) in &pairs {
            let selects = |id: &String| rules.get(id.as_str()).is_some_and(|rule| preset.selects(rule));
            if selects(first) && selects(second) {
                conflicts.push(format!("{}: {first} vs {second}", preset.key()));
            }
        }
    }
    assert!(conflicts.is_empty(), "{conflicts:?}");
}

#[test]
fn the_committed_pairs_name_shipped_rules() {
    let catalog = shipped();
    let missing: Vec<&str> = bundled_conflicts()
        .iter()
        .flat_map(|pair| [pair.first.as_str(), pair.second.as_str()])
        .filter(|id| !catalog.iter().any(|rule| rule.id() == *id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_pairs_are_read_from_the_committed_file() {
    let committed = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../ward-analysis-engine/resources/rule-conflicts.txt")).expect("rule-conflicts.txt");
    assert_eq!(Ok(bundled_conflicts()), parse_conflicts(&committed).as_deref());
    assert_eq!(bundled_conflicts().len(), 35);
    assert_eq!(
        bundled_conflicts()[1],
        RuleConflict::new("ward:java/array-trailing-comma", "ward:java/no-array-trailing-comma", "one requires the trailing comma, the other forbids it")
    );
}

/// A rule gated by an `android.` type or a Dagger Android injector never reports on code that has
/// none.
fn names_android_without_android_types(rule: &RuleDefinition) -> bool {
    let body = rule
        .body()
        .to_lowercase()
        .replace("\\.", ".")
        .replace("androidsupportinjection", "")
        .replace("androidinjection", "");
    // a shape names the import as `#android|androidx '.'` (#1032) instead of the text `android.`
    body.contains("android") && !body.contains("android.") && !body.contains("androidx.") && !body.contains("#android")
}

#[test]
fn a_platform_rule_of_a_platform_free_language_is_gated_by_android_types() {
    let mut platform: Vec<String> = shipped()
        .iter()
        .filter(|rule| PLATFORM_FREE.iter().any(|language| rule.covers(*language)))
        .filter(|rule| names_android_without_android_types(rule))
        .map(|rule| rule.id().to_owned())
        .collect();
    platform.sort();
    assert!(platform.is_empty(), "{platform:?}");
}

fn resolve(text: &str, catalog: &[RuleDefinition]) -> RuleSet {
    RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", text), catalog, 0, bundled_conflicts())
}

#[test]
fn a_rules_file_that_selects_a_removed_rule_is_reported_as_unknown() {
    let catalog = shipped();
    let set = resolve("version = 1\n[select]\ninclude = [\"java.use-of-md5\", \"javascript.tainted-html-string\"]\n", &catalog);
    for removed in ["java.use-of-md5", "javascript.tainted-html-string"] {
        let unknown = format!("unknown rule \"{removed}\"");
        assert!(set.problems().iter().any(|problem| problem.contains(&unknown)), "{removed}: {:?}", set.problems());
    }
}

#[test]
fn the_standard_preset_selects_every_shipped_standard_rule_without_problems() {
    let catalog = shipped();
    let set = resolve("version = 1\n[select]\npreset = \"standard\"\n", &catalog);
    assert!(set.problems().is_empty(), "{:?}", set.problems());
    let missing: Vec<&str> = catalog
        .iter()
        .filter(|rule| rule.presets().contains(&RulePreset::Standard))
        .map(RuleDefinition::id)
        .filter(|id| !set.rules().iter().any(|rule| rule.id() == *id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
