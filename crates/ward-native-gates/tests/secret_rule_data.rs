//! The generated secret rules hold the rules of the pinned Gitleaks list, compile, use the Java
//! forms of POSIX classes and named groups, and ship with their global allowlist. `ward-cli` bundles
//! the same two files for `ward-rules.toml`, so both copies must stay equal.

mod paths;

use std::fs;
use ward_native_gates::infrastructure::secrets::{bundled_definitions, bundled_rules, rule_of};

const PINNED: &str = "catalog/upstream/gitleaks-8.30.1.txt";
const PREFIX: &str = "ward:secrets/";
const RULE_COUNT: usize = 222;
const RULES_WITH_PATH: usize = 5;
const RESOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/resources/secrets");
const CLI_RESOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ward-cli/resources/rules/secrets");

#[test]
fn the_ids_equal_the_pinned_gitleaks_list() {
    let text = fs::read_to_string(paths::fixtures_root().join(PINNED)).expect("the pinned list");
    let mut pinned: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| format!("{PREFIX}{}", line.split('\t').next().unwrap_or_default()))
        .collect();
    pinned.sort();
    let mut ids: Vec<String> = bundled_definitions().expect("definitions").iter().map(|rule| rule.id().to_owned()).collect();
    ids.sort();
    assert_eq!(ids.len(), RULE_COUNT);
    assert_eq!(ids, pinned);
}

#[test]
fn every_rule_and_the_allowlist_compile_and_five_rules_have_a_path() {
    let (rules, global) = bundled_rules().expect("every regex and path compiles");
    assert_eq!(rules.len(), RULE_COUNT);
    assert_eq!(global.len(), 1);
    for definition in bundled_definitions().expect("definitions") {
        assert!(rule_of(&definition).is_ok(), "{}", definition.id());
    }
    assert_eq!(rules.iter().filter(|rule| rule.path.is_some()).count(), RULES_WITH_PATH);
}

#[test]
fn the_posix_classes_and_named_groups_are_translated() {
    let data = fs::read_to_string(format!("{RESOURCES}/secrets.toml")).expect("secrets.toml");
    assert!(!data.contains("[[:alnum:]]"));
    assert!(!data.contains("(?P<"));
    // The Gitleaks `[[:alnum:]]{14}` of the Airtable token; #1038 wrote it as an ASCII class, which
    // fancy-regex reads as Java read `\p{Alnum}`.
    assert!(data.contains("pat[A-Za-z0-9]{14}"));
}

#[test]
fn the_global_allowlist_has_paths_regexes_and_stopwords() {
    let text = fs::read_to_string(format!("{RESOURCES}/secrets-allowlist.toml")).expect("allowlist");
    let table: toml::Table = text.parse().expect("toml");
    for key in ["paths", "regexes", "stopwords"] {
        assert!(table.get(key).and_then(toml::Value::as_array).is_some_and(|items| !items.is_empty()), "{key}");
    }
}

#[test]
fn ward_cli_bundles_the_same_secret_files() {
    for file in ["secrets.toml", "secrets-allowlist.toml"] {
        let own = fs::read_to_string(format!("{RESOURCES}/{file}")).expect(file);
        let cli = fs::read_to_string(format!("{CLI_RESOURCES}/{file}")).expect(file);
        assert!(own == cli, "{file} differs between ward-native-gates and ward-cli");
    }
}
