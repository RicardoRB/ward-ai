//! Contracts of the presets over the whole bundled catalog (#698): no preset enables two rules that
//! contradict each other (#685, #695), a rule written for a platform is not shipped for a language
//! that runs on every platform without an Android type or injector gating it (#686, #940), and a
//! removed rule id is unknown like any other missing id.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::selection::{RuleConfigFile, RuleConflict, RuleSet, bundled_conflicts, parse_conflicts};
use ward_analysis_engine::domain::rule::{PresetVersion, RuleDefinition, RulePreset};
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
    assert_eq!(bundled_conflicts().len(), 36);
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
    RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", text), catalog, bundled_conflicts())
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

/// The ids of `testdata/presets/since-0.14.0/<language>.txt`: the rules that were in a preset when
/// `preset-version` arrived, by language.
fn baseline() -> BTreeMap<String, String> {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/presets/since-0.14.0");
    let mut ids = BTreeMap::new();
    for entry in std::fs::read_dir(directory).expect("since-0.14.0 folder") {
        let path = entry.expect("entry").path();
        let language = path.file_stem().and_then(|name| name.to_str()).expect("file name").to_owned();
        for id in std::fs::read_to_string(&path).expect("baseline file").lines().filter(|line| !line.starts_with('#') && !line.is_empty()) {
            assert!(id.starts_with(&format!("ward:{language}/")), "{id} is listed in since-0.14.0/{language}.txt");
            assert!(ids.insert(id.to_owned(), language.clone()).is_none(), "{id} is listed twice");
        }
    }
    ids
}

#[test]
fn a_rule_that_enters_a_preset_records_the_release_it_enters_in() {
    let baseline = baseline();
    let current = PresetVersion::current();
    let mut problems = Vec::new();
    for rule in shipped().iter().filter(|rule| rule.presets().iter().any(|preset| matches!(preset, RulePreset::Standard | RulePreset::Strict))) {
        match (baseline.contains_key(rule.id()), rule.recorded_preset_since()) {
            (false, None) => problems.push(format!("{} is in a preset but has no preset-since and is not in testdata/presets/since-0.14.0", rule.id())),
            (true, Some(version)) if version != PresetVersion::FIRST => problems.push(format!("{} is in since-0.14.0 but records preset-since {version}", rule.id())),
            (_, Some(version)) if version > current => problems.push(format!("{} records preset-since {version}, later than this release {current}", rule.id())),
            _ => {}
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_pinned_strict_preset_keeps_every_rule_that_was_in_it_in_0_14_0() {
    let catalog = shipped();
    let baseline = baseline();
    let set = resolve("version = 1\n[select]\npreset = \"strict\"\npreset-version = \"0.14.0\"\n", &catalog);
    assert!(set.problems().is_empty(), "{:?}", set.problems());
    let missing: Vec<&str> = baseline
        .keys()
        .map(String::as_str)
        .filter(|id| catalog.iter().any(|rule| rule.id() == *id && RulePreset::Strict.selects(rule)))
        .filter(|id| !set.rules().iter().any(|rule| rule.id() == *id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    let later: Vec<&str> = set.rules().iter().filter(|rule| rule.preset_since() > PresetVersion::FIRST).map(|rule| rule.id()).collect();
    assert!(later.is_empty(), "{later:?}");
}

const BASELINE_HEADER: &str = "# The rules that were in a preset when 0.14.0 added `preset-version`; their `preset-since` is 0.14.0 and the rule row names none.\n# A rule that enters a preset later names its release in `preset-since` and is not listed here. Checked by preset_contract.rs.\n";

/// `WARD_PRESET_SINCE_WRITE=1 cargo test -p ward-cli --test preset_contract` rewrites the baseline
/// from the preset rules, until 0.14.0 is released; after the version bump it refuses, so a later
/// release cannot move its rules into the baseline.
#[test]
fn the_baseline_is_rewritten_on_request_before_the_release_only() {
    if std::env::var_os("WARD_PRESET_SINCE_WRITE").is_none() {
        return;
    }
    assert_eq!(PresetVersion::current(), PresetVersion::FIRST, "the since-0.14.0 baseline is frozen once the workspace version is past 0.14.0");
    let mut by_language: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let catalog = shipped();
    for rule in catalog.iter().filter(|rule| rule.presets().iter().any(|preset| matches!(preset, RulePreset::Standard | RulePreset::Strict))) {
        if rule.recorded_preset_since().is_none_or(|version| version == PresetVersion::FIRST) {
            let language = rule.id().strip_prefix("ward:").and_then(|rest| rest.split('/').next()).expect("ward:<group>/<name>");
            by_language.entry(language.to_owned()).or_default().push(rule.id());
        }
    }
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/presets/since-0.14.0");
    for (language, mut ids) in by_language {
        ids.sort_unstable();
        std::fs::write(directory.join(format!("{language}.txt")), format!("{BASELINE_HEADER}{}\n", ids.join("\n"))).expect("write baseline");
    }
}
