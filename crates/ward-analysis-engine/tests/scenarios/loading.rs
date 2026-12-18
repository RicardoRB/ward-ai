//! Given a rule TOML whose option is out of range, when the rules load, then loading fails with
//! the same message as 0.12.x.
use super::common::forbidden;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::rule::RuleFile;
use ward_analysis_engine::application::selection::{RuleConfigFile, RuleSet};
use ward_analysis_engine::domain::rule::{RuleDefinition, RuleOption, RulePreset};

const RULE_FILE: &str = r#"
[[rules]]
id = "ward:java/method-length"
language = "java"
capability = "syntax"
severity = "error"
category = "sizes"
presets = ["standard"]
options.max = { type = "integer", min = 1 }
body = '''
check = "forbidden-node"
kinds = ["methodDeclaration"]
message = "too long"
max = 5
'''
"#;

fn catalog() -> Vec<RuleDefinition> {
    RuleFile::read("rules/java.toml", RULE_FILE).expect("rule file")
}

fn resolve(config: &str) -> RuleSet {
    RuleSet::resolve(
        &RuleConfigFile::parse("ward-rules.toml", config),
        &catalog(),
        0,
        &[],
    )
}

#[test]
fn a_rule_row_keeps_its_metadata() {
    let rule = &catalog()[0];
    assert_eq!(rule.category(), "sizes");
    assert!(RulePreset::Standard.selects(rule));
    assert_eq!(rule.options(), [RuleOption::integer("max", 1)]);
}

#[test]
fn option_out_of_range_in_ward_rules_names_file_table_and_key() {
    let set = resolve("version = 1\n[rules.java.method-length]\nmax = 0\n");
    assert!(set.rules().is_empty());
    assert_eq!(
        set.problems(),
        ["ward-rules.toml: [rules.java.method-length] max: expected an integer >= 1, got 0"]
    );
}

#[test]
fn a_valid_option_reaches_the_rule_body_and_severity_is_applied() {
    let set = resolve("version = 1\n[rules.java.method-length]\nmax = 9\nseverity = \"warning\"\n");
    assert_eq!(set.problems(), Vec::<String>::new());
    assert!(set.rules()[0].body().contains("max = 9"));
}

#[test]
fn every_problem_of_the_file_is_reported_together() {
    let set = resolve(
        "version = 1\n[rules.java.method-length]\nmax = \"big\"\nseverity = \"fatal\"\nfoo = 1\n\
         [rules.java.nope]\nmax = 1\n",
    );
    assert_eq!(
        set.problems(),
        [
            "ward-rules.toml: [rules.java.method-length] max: expected an integer >= 1, got \"big\"",
            "ward-rules.toml: [rules.java.method-length] severity: expected \"error\" or \"warning\", got \"fatal\"",
            "ward-rules.toml: [rules.java.method-length] foo: unknown option; this rule has options [max], besides severity and exclude-paths",
            "ward-rules.toml: [rules.java.nope]: unknown rule id",
        ]
    );
}

#[test]
fn a_rule_that_is_not_selected_cannot_be_tuned() {
    let set =
        resolve("version = 1\n[select]\npreset = \"none\"\n[rules.java.method-length]\nmax = 2\n");
    assert_eq!(
        set.problems(),
        [
            "ward-rules.toml: [rules.java.method-length]: the rule is not selected; add it to [select] include or remove this table"
        ]
    );
}

#[test]
fn a_declaration_with_min_above_max_skips_the_whole_file() {
    let broken = RULE_FILE.replace("min = 1", "min = 5, max = 1");
    let error = RuleFile::read("rules/java.toml", &broken).expect_err("must fail");
    assert_eq!(
        error.to_string(),
        "Analysis rule file 'rules/java.toml' cannot be used: option 'max' has min greater than max. Its rules are skipped."
    );
}

#[test]
fn a_file_that_is_not_toml_or_has_an_unknown_language_is_named() {
    let error = RuleFile::read("rules/x.toml", "[[rules]\n").expect_err("must fail");
    assert_eq!(
        error.to_string(),
        "Analysis rule file 'rules/x.toml' cannot be used: it is not valid TOML. Its rules are skipped."
    );
    let language = RULE_FILE.replace("language = \"java\"", "language = \"cobol\"");
    let error = RuleFile::read("rules/x.toml", &language).expect_err("must fail");
    assert_eq!(
        error.to_string(),
        "Analysis rule file 'rules/x.toml' cannot be used: 'language' value 'cobol' is not supported. Its rules are skipped."
    );
}

#[test]
fn a_forbidden_rule_helper_builds_a_valid_definition() {
    let rule = forbidden("ward:java/x", AnalysisLanguage::Java, &["a", "b"], "");
    assert!(rule.body().contains("kinds = [\"a\", \"b\"]"));
}

#[test]
fn the_global_exclude_list_matches_unix_and_windows_paths_and_leaves_rule_excludes_alone() {
    let set = resolve(
        "version = 1\n[exclude]\npaths = [\"**/*.test.ts\", \"tests/**\", \"components/ui/**\"]\n\
         [select]\ninclude = [\"java.method-length\"]\n[rules.java.method-length]\nexclude-paths = [\"gen/**\"]\n",
    );
    assert_eq!(set.problems(), Vec::<String>::new());
    let global = set.global_excludes();
    for path in ["a.test.ts", "src/a.test.ts", "tests/x/y.ts", "components/ui/button.tsx", "src\\a.test.ts", "tests\\x\\y.ts"] {
        assert!(global.excludes(path), "{path}");
    }
    for path in ["src/a.ts", "test/x.ts", "gen/A.java"] {
        assert!(!global.excludes(path), "{path}");
    }
    assert_eq!(set.exclude_paths().len(), 1);
}

#[test]
fn a_global_exclude_list_with_a_bad_shape_or_glob_names_file_table_and_key() {
    let set = resolve("version = 1\n[exclude]\npaths = [\"{a\"]\nother = 1\n");
    assert_eq!(
        set.problems(),
        [
            "ward-rules.toml: [exclude] other: unknown key; expected \"paths\"",
            "ward-rules.toml: [exclude] paths: invalid glob \"{a\"",
        ]
    );
    let set = resolve("version = 1\n[exclude]\npaths = \"tests/**\"\n");
    assert_eq!(set.problems(), ["ward-rules.toml: [exclude] paths: expected a list of glob strings, got \"tests/**\""]);
}
