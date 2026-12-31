//! The scenarios of #1031, offline: the seeded sample, the minimum precision per preset, the
//! approximations and the reason of a label, as every corpus test applies them.

#[path = "support/precision.rs"]
mod precision;

#[path = "support/report_rows.rs"]
mod report_rows;

use precision::{Place, SAMPLE, limit, limit_to, minimum, parse_labels, label_problems, rule_line, sample};
use report_rows::rule_rows;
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

/// The problems of a rule whose findings are all of low certainty, the first `tp` right and the next `fp` false.
fn check_low(rule: &RuleDefinition, tp: usize, fp: usize, listed: bool) -> Vec<String> {
    let all = places(tp + fp);
    let found = found_of(rule, &all);
    let approximations = if listed { found.clone() } else { BTreeSet::new() };
    label_problems(std::slice::from_ref(rule), &found, &found, &labels_of(rule, &all, tp, fp), &approximations, |_| true)
}

#[test]
fn low_findings_are_reported_apart_and_do_not_count_in_the_precision_of_the_sure_ones() {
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
    let problems = label_problems(&[rule], &found, &low, &labels, &BTreeSet::new(), |_| true);
    assert_eq!(problems, vec!["ward:java/sample has low-certainty precision 0 % (tp 0, fp 2), below the 90 % of every rule".to_owned()]);
}

#[test]
fn a_low_certainty_sample_below_90_percent_fails_naming_the_rule_its_precision_and_the_minimum() {
    let rule = rule("\"strict\"", "naming");
    assert_eq!(check_low(&rule, 18, 2, false), Vec::<String>::new());
    let failures = check_low(&rule, 17, 3, false);
    assert_eq!(failures, vec!["ward:java/sample has low-certainty precision 85 % (tp 17, fp 3), below the 90 % of every rule".to_owned()]);
}

#[test]
fn a_small_low_certainty_sample_is_labelled_whole_and_has_the_same_minimum() {
    let rule = rule("\"strict\"", "naming");
    assert_eq!(check_low(&rule, 0, 1, false).len(), 1);
    assert_eq!(check_low(&rule, 1, 0, false), Vec::<String>::new());
    let found = found_of(&rule, &places(3));
    let unlabelled = label_problems(std::slice::from_ref(&rule), &found, &found, &BTreeMap::new(), &BTreeSet::new(), |_| true);
    assert_eq!(unlabelled.len(), 3, "{unlabelled:?}");
}

#[test]
fn no_list_and_no_preset_exempts_a_rule_from_the_low_certainty_minimum() {
    assert_eq!(check_low(&rule("\"standard\"", "naming"), 1, 1, true).len(), 1);
    assert_eq!(check_low(&rule("", "naming"), 1, 1, false).len(), 1);
}

#[test]
fn an_approximation_needs_a_reason_and_an_issue_number() {
    let text = "# header\nr | a.rs:1 | the reason | #12\nr | a.rs:2 | no issue | later\nr | a.rs:3 | only three parts\n";
    assert_eq!(precision::approximations(text), BTreeSet::from([("r".to_owned(), "a.rs:1".to_owned())]));
}

#[test]
fn a_missing_labels_file_lists_every_sampled_finding_as_a_row_to_label() {
    let (labels, approximations) = precision::read_corpus(std::path::Path::new("missing-folder"), "none");
    assert!(labels.is_empty() && approximations.is_empty());
    let rule = rule("\"standard\"", "naming");
    let problems = label_problems(std::slice::from_ref(&rule), &found_of(&rule, &places(2)), &BTreeSet::new(), &labels, &approximations, |_| true);
    assert_eq!(problems, vec!["ward:java/sample | src/File0.java:0 | ? | ".to_owned(), "ward:java/sample | src/File1.java:1 | ? | ".to_owned()]);
}

#[test]
fn the_places_of_findings_are_one_per_rule_and_line_with_the_low_confidence_apart() {
    use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity, Certainty, FindingDetail};
    let make = |file: &str, line: usize| {
        let detail = FindingDetail { rule_id: "r".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
        AnalysisFinding::new(detail, Some(file.to_owned()), Some((line, 1))).expect("finding")
    };
    let (sure, guessed) = (make("a.rs", 3), make("b.rs", 4).with_certainty(Certainty::Low));
    let (found, low) = precision::found_places([&sure, &sure, &guessed]);
    assert_eq!(found.len(), 2);
    assert_eq!(low, BTreeSet::from([("r".to_owned(), "b.rs:4".to_owned())]));
}

#[test]
fn a_limited_run_keeps_only_the_changed_rules_and_their_report_rows() {
    let rules = vec![rule("\"standard\"", "style"), rule("\"strict\"", "security")];
    let ids = BTreeSet::from(["ward:java/sample".to_owned()]);
    assert_eq!(limit_to(rules.clone(), &ids).len(), 2);
    assert!(limit_to(rules.clone(), &BTreeSet::new()).is_empty());
    // Without WARD_CORPUS_CHANGED nothing is left out.
    assert_eq!(limit(rules).len(), 2);
    let report: Vec<String> = ["a | files 3 | not analysed 0", "rules 2 | findings 5", "ward:java/x | findings 1", "security | ward:java/y | findings 2"].map(str::to_owned).to_vec();
    assert_eq!(rule_rows(report), ["ward:java/x | findings 1", "security | ward:java/y | findings 2"]);
}
