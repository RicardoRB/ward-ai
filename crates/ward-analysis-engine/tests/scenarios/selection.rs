//! Given a `ward-rules.toml` that includes, excludes and configures rules, when the rule set is
//! selected, then it equals the Java selection.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity};
use ward_analysis_engine::application::selection::{RuleConfigFile, RuleConflict, parse_conflicts, select};
use ward_analysis_engine::domain::rule::{PresetVersion, RuleCapability, RuleDefinition, RulePreset};

fn rule(
    id: &str,
    language: Option<AnalysisLanguage>,
    presets: &[RulePreset],
    category: &str,
) -> RuleDefinition {
    let (languages, capability) = match language {
        Some(language) => (vec![language], RuleCapability::Syntax),
        None => (vec![], RuleCapability::Text),
    };
    RuleDefinition::new(id, languages, capability, AnalysisSeverity::Error, "")
        .expect("rule")
        .with_metadata(category, presets.iter().copied(), [])
}

fn catalog() -> Vec<RuleDefinition> {
    use AnalysisLanguage::{Java, Python};
    use RulePreset::{Standard, Strict};
    vec![
        rule("ward:java/a", Some(Java), &[Standard], "style"),
        rule("ward:java/b", Some(Java), &[Strict], "security"),
        rule("ward:python/c", Some(Python), &[Standard], "naming"),
        rule("ward:java/d", Some(Java), &[], "style"),
        rule("ward:secrets/t", None, &[], "secrets"),
        rule("ward:java/p", Some(Java), &[Standard], "style"),
        rule("ward:java/q", Some(Java), &[Standard], "style"),
    ]
}

fn selected(config: &str) -> (Vec<String>, Vec<String>) {
    let file = RuleConfigFile::parse("ward-rules.toml", config);
    let conflicts = [RuleConflict::new(
        "ward:java/p",
        "ward:java/q",
        "they contradict",
    )];
    let result = select(file.select(), &catalog(), &conflicts);
    (
        result.ids().iter().cloned().collect(),
        result.problems().to_vec(),
    )
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter()
        .map(|id| (*id).to_owned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[test]
fn the_default_selects_the_standard_rules_and_every_text_rule() {
    let (found, problems) = selected("version = 1\n");
    assert_eq!(
        found,
        ids(&[
            "ward:java/a",
            "ward:python/c",
            "ward:secrets/t",
            "ward:java/p",
            "ward:java/q"
        ])
    );
    assert_eq!(problems.len(), 1, "p and q contradict: {problems:?}");
}

#[test]
fn strict_selects_the_standard_rules_too() {
    let (found, _) =
        selected("version = 1\n[select]\npreset = \"strict\"\nexclude = [\"java.q\"]\n");
    assert_eq!(
        found,
        ids(&[
            "ward:java/a",
            "ward:java/b",
            "ward:python/c",
            "ward:java/p",
            "ward:secrets/t"
        ])
    );
}

#[test]
fn languages_and_categories_narrow_the_preset_and_include_and_exclude_edit_it() {
    let config = "version = 1\n[select]\nlanguages = [\"java\"]\ncategories = [\"style\"]\n\
                  include = [\"java.b\"]\nexclude = [\"java.a\", \"java.q\"]\n";
    let (found, problems) = selected(config);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(
        found,
        ids(&["ward:java/b", "ward:java/p", "ward:secrets/t"])
    );
}

#[test]
fn the_agent_preset_is_strict_for_defects_and_standard_for_taste() {
    let (found, _) =
        selected("version = 1\n[select]\npreset = \"agent\"\nexclude = [\"java.q\"]\n");
    assert_eq!(
        found,
        ids(&[
            "ward:java/a",
            "ward:java/b",
            "ward:python/c",
            "ward:java/p",
            "ward:secrets/t"
        ])
    );
}

#[test]
fn values_that_name_nothing_are_reported_in_java_order() {
    let config = "version = 1\n[select]\npreset = \"loose\"\nlanguages = [\"cobol\"]\ncategories = [\"nope\"]\n\
                  include = [\"ward:java/a\", \"java.zzz\", \"build.x\"]\nexclude = [\"java.yyy\"]\n";
    let (found, problems) = selected(config);
    assert_eq!(found, ids(&["ward:secrets/t"]));
    assert_eq!(
        problems,
        [
            "ward-rules.toml: [select] preset: expected one of [none, standard, strict, agent], got \"loose\"",
            "ward-rules.toml: [select] languages: unknown language \"cobol\"; expected [java, kotlin, typescript, javascript, python, swift, rust, csharp, openapi, android]",
            "ward-rules.toml: [select] categories: unknown category \"nope\"; expected one of [naming, secrets, security, style]",
            "ward-rules.toml: [select] include: \"ward:java/a\": name the rule <language>.<rule-name>; write \"java.a\"",
            "ward-rules.toml: [select] include: unknown rule \"java.zzz\"",
            "ward-rules.toml: [select] exclude: unknown rule \"java.yyy\"",
        ]
    );
}

#[test]
fn a_selection_with_both_rules_of_a_contradicting_pair_is_rejected() {
    let (_, problems) = selected("version = 1\n");
    assert_eq!(
        problems,
        [
            "ward-rules.toml: [select] include: \"ward:java/p\" and \"ward:java/q\" contradict each other (they contradict); exclude one of them"
        ]
    );
}

#[test]
fn the_shape_of_the_file_is_checked() {
    let file = RuleConfigFile::parse(
        "ward-rules.toml",
        "version = 2\nextra = 1\n[select]\npreset = 3\nlanguages = \"java\"\nwho = 1\n[rules.\"ward:java/a\"]\nx = 1\n",
    );
    assert_eq!(
        file.problems(),
        [
            "ward-rules.toml: extra: unknown key; expected [version, select, exclude, rules, target-version]",
            "ward-rules.toml: version: expected 1, got 2",
            "ward-rules.toml: [rules.\"ward:java/a\"]: name the table [rules.<language>.<rule-name>]; write [rules.java.a]",
            "ward-rules.toml: [select] who: unknown key; expected [preset, preset-version, languages, categories, include, exclude]",
            "ward-rules.toml: [select] preset: expected a string, got 3",
            "ward-rules.toml: [select] languages: expected a list of strings, got \"java\"",
        ]
    );
}

#[test]
fn conflict_lines_skip_comments_and_blank_lines() {
    let pairs = parse_conflicts("# pairs\n\nward:java/a | ward:java/no-a | one wants it, the other not\n");
    assert_eq!(pairs.as_deref(), Ok(&[RuleConflict::new("ward:java/a", "ward:java/no-a", "one wants it, the other not")][..]));
}

#[test]
fn a_conflict_line_without_a_reason_is_refused() {
    let error = parse_conflicts("ward:java/a | ward:java/no-a\n").unwrap_err();
    assert!(error.contains("expected 'first | second | reason'"), "{error}");
}

fn pinned(config: &str) -> (Vec<String>, Vec<String>) {
    use RulePreset::{Standard, Strict};
    let later = PresetVersion::parse("0.14.1");
    let catalog = vec![
        rule("ward:java/old", Some(AnalysisLanguage::Java), &[Standard], "style"),
        rule("ward:java/new", Some(AnalysisLanguage::Java), &[Strict], "style").with_preset_since(later),
        rule("ward:secrets/t", None, &[], "secrets").with_preset_since(later),
    ];
    let result = select(RuleConfigFile::parse("ward-rules.toml", config).select(), &catalog, &[]);
    (result.ids().iter().cloned().collect(), result.problems().to_vec())
}

#[test]
fn a_pinned_preset_keeps_only_the_rules_that_were_in_it_then() {
    let pin = "version = 1\n[select]\npreset = \"strict\"\npreset-version = \"0.14.0\"\n";
    let (found, problems) = pinned(pin);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(found, ids(&["ward:java/old", "ward:secrets/t"]));
}

#[test]
fn a_pinned_preset_still_takes_an_included_rule_and_no_pin_takes_all() {
    let included = "version = 1\n[select]\npreset = \"strict\"\npreset-version = \"0.14.0\"\ninclude = [\"java.new\"]\n";
    assert_eq!(pinned(included).0, ids(&["ward:java/old", "ward:java/new", "ward:secrets/t"]));
    let (found, _) = pinned("version = 1\n[select]\npreset = \"strict\"\n");
    assert_eq!(found, ids(&["ward:java/old", "ward:java/new", "ward:secrets/t"]));
}

#[test]
fn a_preset_version_that_is_no_supported_release_is_rejected() {
    for wrong in ["0.13.1", "9.0.0", "0.14", "latest"] {
        let (_, problems) = pinned(&format!("version = 1\n[select]\npreset-version = \"{wrong}\"\n"));
        assert_eq!(problems.len(), 1, "{wrong}: {problems:?}");
        assert!(problems[0].contains("preset-version") && problems[0].contains(wrong), "{problems:?}");
    }
}

/// #1257: a deprecated `[select]` key is read as its replacement, with no problem about the old key.
#[test]
fn a_deprecated_select_key_is_read_as_its_replacement() {
    use ward_analysis_engine::application::deprecation::DeprecatedKey;
    let row = DeprecatedKey { file: "ward-rules.toml", table: "select", key: "only", replacement: "include", since: "0.14.0" };
    let text = "version = 1\n[select]\nonly = [\"java.a\"]\n";
    let file = RuleConfigFile::parse_with("ward-rules.toml", text, &[row]);
    assert_eq!(file.select().include, ["java.a"]);
    assert!(file.problems().is_empty(), "{:?}", file.problems());
    let without = RuleConfigFile::parse_with("ward-rules.toml", text, &[]);
    assert!(without.problems().iter().any(|problem| problem.contains("only")), "{:?}", without.problems());
}
