//! The scenarios of #1031, offline: the seeded sample, the minimum precision per preset, the
//! approximations and the reason of a label, as every corpus test applies them.

#[path = "support/precision.rs"]
mod precision;

use precision::{Place, SAMPLE, minimum, parse_labels, label_problems, rule_line, sample};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::application::rule::RuleFile;
use ward_analysis_engine::domain::rule::RuleDefinition;

fn rule(presets: &str, category: &str) -> RuleDefinition {
    let text = format!(
        "[[rules]]\nid = \"ward:java/sample\"\nlanguage = \"java\"\ncapability = \"syntax\"\nseverity = \"error\"\n\
         category = \"{category}\"\npresets = [{presets}]\nbody = '''\ncheck = \"forbidden-node\"\nkinds = [\"methodDeclaration\"]\nmessage = \"m\"\n'''\n"
    );
    RuleFile::read("rules/java.toml", &text).expect("rule").remove(0)
}

fn places(count: usize) -> BTreeSet<String> {
    (0..count).map(|n| format!("src/File{n}.java:{n}")).collect()
}

fn found_of(rule: &RuleDefinition, places: &BTreeSet<String>) -> BTreeSet<Place> {
    places.iter().map(|place| (rule.id().to_owned(), place.clone())).collect()
}

/// A label row for each place: `tp` for the first `tp` places, `fp` for the next `fp`.
fn labels_of(rule: &RuleDefinition, places: &BTreeSet<String>, tp: usize, fp: usize) -> BTreeMap<Place, String> {
    places
        .iter()
        .enumerate()
        .map(|(n, place)| ((rule.id().to_owned(), place.clone()), if n < tp { "tp" } else if n < tp + fp { "fp" } else { "un" }.to_owned()))
        .collect()
}

fn check(rule: &RuleDefinition, tp: usize, fp: usize, listed: bool) -> Vec<String> {
    let all = places(tp + fp);
    let found = found_of(rule, &all);
    let approximations = if listed { found.clone() } else { BTreeSet::new() };
    label_problems(std::slice::from_ref(rule), &found, &BTreeSet::new(), &labels_of(rule, &all, tp, fp), &approximations, |_| true)
}

#[test]
fn a_rule_with_55_findings_requires_the_same_20_on_every_run() {
    let rule = rule("\"standard\"", "naming");
    let all = places(55);
    let first = sample(&rule, &all);
    assert_eq!(first.len(), SAMPLE);
    assert_eq!(first, sample(&rule, &all.iter().rev().cloned().collect()));
    let path_order: BTreeSet<String> = all.iter().take(SAMPLE).cloned().collect();
    assert_ne!(first, path_order, "the sample is not the first findings in path order");
    let unlabelled = label_problems(std::slice::from_ref(&rule), &found_of(&rule, &all), &BTreeSet::new(), &BTreeMap::new(), &BTreeSet::new(), |_| true);
    assert_eq!(unlabelled.len(), SAMPLE);
}

#[test]
fn a_rule_with_20_findings_or_a_security_rule_has_every_finding_labelled() {
    assert_eq!(sample(&rule("\"standard\"", "naming"), &places(20)).len(), 20);
    assert_eq!(sample(&rule("\"standard\"", "security"), &places(55)).len(), 55);
}

#[test]
fn a_standard_rule_at_90_percent_fails_naming_the_rule_and_the_precision() {
    let failures = check(&rule("\"standard\"", "naming"), 18, 2, true);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("ward:java/sample") && failures[0].contains("90 %"), "{failures:?}");
}

#[test]
fn a_strict_only_rule_with_18_tp_and_2_listed_fp_passes() {
    assert_eq!(check(&rule("\"strict\"", "naming"), 18, 2, true), Vec::<String>::new());
}

#[test]
fn a_false_positive_that_the_approximations_do_not_list_fails_whatever_the_precision() {
    let failures = check(&rule("\"strict\"", "naming"), 19, 1, false);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("not listed"));
}

#[test]
fn a_rule_in_no_preset_has_no_minimum() {
    assert_eq!(minimum(&rule("", "naming")), None);
    assert_eq!(minimum(&rule("\"strict\"", "naming")), Some(90));
    assert_eq!(minimum(&rule("\"standard\"", "naming")), Some(95));
}

#[test]
fn a_label_without_a_reason_fails() {
    for text in ["ward:java/sample | a.java:1 | tp\n", "ward:java/sample | a.java:1 | tp | \n", "ward:java/sample | a.java:1 | maybe | why\n"] {
        assert!(parse_labels(text).is_err(), "{text}");
    }
    assert_eq!(parse_labels("# note\nward:java/sample | a.java:1 | fp | the name is a keyword\n").expect("labels").len(), 1);
}

#[test]
fn low_findings_are_reported_apart_and_never_fail_the_threshold() {
    let rule = rule("\"standard\"", "naming");
    let all = places(4);
    let found = found_of(&rule, &all);
    let low: BTreeSet<Place> = found.iter().skip(2).cloned().collect();
    let labels = labels_of(&rule, &all, 2, 2);
    let line = rule_line(&rule, &found, &low, &labels);
    assert_eq!(
        line,
        "ward:java/sample | findings 4 | labelled 2 | tp 2 | fp 0 | un 0 | precision 100 % | low 2 | low labelled 2 | low tp 0 | fp 2 | un 0 | precision 0 %"
    );
    let listed = BTreeSet::new();
    assert_eq!(label_problems(&[rule], &found, &low, &labels, &listed, |_| true), Vec::<String>::new());
}
