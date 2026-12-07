//! Contracts of the presets over the whole bundled catalog (#698): no preset enables two rules that
//! contradict each other (#685, #695), a rule written for a platform is not shipped for a language
//! that runs on every platform without an Android type or injector gating it (#686, #940), and a
//! removed rule id is unknown like any other missing id.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::selection::{RuleConfigFile, RuleSet};
use ward_analysis_engine::domain::rule::{RuleDefinition, RulePreset};
use ward_cli::infrastructure::analysis::bundled_catalog;

/// The pairs that no code can pass both, as 0.12.x `RuleConflicts` listed them; every `X` / `no-X`
/// pair of the catalog is added to them.
const CONFLICTS: [(&str, &str); 3] = [
    // One asks for the modifier the other calls redundant.
    ("ward:java/interface-member-implied-modifier", "ward:java/redundant-modifier"),
    // One requires the trailing comma, the other forbids it.
    ("ward:java/array-trailing-comma", "ward:java/no-array-trailing-comma"),
    // One requires an explicit super() call, the other forbids it.
    ("ward:java/call-super-in-constructor", "ward:java/avoid-no-argument-super-constructor-call"),
];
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
    let mut pairs: Vec<(String, String)> = CONFLICTS.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect();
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
    let missing: Vec<&str> = CONFLICTS
        .iter()
        .flat_map(|(a, b)| [*a, *b])
        .filter(|id| !catalog.iter().any(|rule| rule.id() == *id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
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
    body.contains("android") && !body.contains("android.") && !body.contains("androidx.")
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
    RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", text), catalog, 0, &[])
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
