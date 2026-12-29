//! #1257: the configuration format is frozen from 0.14.0. A key of `ward.toml` or `ward-rules.toml`
//! that changes is deprecated first (`DEPRECATED_KEYS`: old key, replacement, release), and a later
//! minor release may remove it. `testdata/config/keys-0.14.0.txt` lists the keys of the frozen format:
//! the committed JSON schema of `ward-rules.toml` (rule tables and options aside) and the keys the
//! `ward.toml` reader accepts at the top level and in `[cache]`. A key of the list that the format no
//! longer has needs a row deprecated in an earlier minor release than the running one.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use ward_analysis_engine::application::deprecation::{DeprecatedKey, DEPRECATED_KEYS};
use ward_cli::domain::config::ConfigurationReader;
use ward_cli::infrastructure::config::TomlConfigurationReader;

fn repository() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `(major, minor)` of a `major.minor.patch` version.
fn minor(version: &str) -> (u32, u32) {
    let mut parts = version.split('.').map(|part| part.parse::<u32>().expect("a number"));
    (parts.next().expect("major"), parts.next().expect("minor"))
}

/// The frozen keys as `(file, dotted path)`.
fn frozen() -> Vec<(String, String)> {
    let text = fs::read_to_string(repository().join("testdata/config/keys-0.14.0.txt")).expect("keys-0.14.0.txt");
    text.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).map(|line| {
        let (file, path) = line.split_once(' ').expect("file and key");
        (file.to_owned(), path.to_owned())
    }).collect()
}

/// The dotted key paths of the committed schema, without the rule tables.
fn schema_keys() -> BTreeSet<String> {
    let schema: serde_json::Value = serde_json::from_str(&fs::read_to_string(repository().join("website/public/schemas/ward-rules.schema.json")).expect("schema")).expect("json");
    let mut keys = BTreeSet::new();
    collect(&schema["properties"], "", &mut keys);
    keys
}

fn collect(properties: &serde_json::Value, prefix: &str, keys: &mut BTreeSet<String>) {
    for (name, schema) in properties.as_object().into_iter().flatten() {
        let path = format!("{prefix}{name}");
        keys.insert(path.clone());
        if name != "rules" {
            collect(&schema["properties"], &format!("{path}."), keys);
        }
    }
}

/// True when the `ward.toml` reader accepts `path`, a top-level key or a key of `[cache]`.
fn ward_toml_accepts(path: &str) -> bool {
    let document = match path.split_once('.') {
        Some((table, key)) => format!("version = 2\n[{table}]\n{key} = 0\n"),
        None => format!("version = 2\n{path} = {{}}\n"),
    };
    let dir = std::env::temp_dir().join(format!("ward-config-format-{}-{}", std::process::id(), path.replace('.', "-")));
    fs::create_dir_all(&dir).expect("create");
    fs::write(dir.join("ward.toml"), document).expect("write");
    let verdict = TomlConfigurationReader.read(&dir.join("ward.toml")).err().map(|error| error.to_string());
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    verdict.is_none_or(|message| !["Unknown top-level key", "is no longer supported", "is not a key of this table"].iter().any(|unknown| message.contains(unknown)))
}

fn kept(file: &str, path: &str) -> bool {
    if file == "ward.toml" { ward_toml_accepts(path) } else { schema_keys().contains(path) }
}

/// The frozen keys that `kept` no longer has and `rows` did not deprecate in a minor release before `running`.
fn removals_without_deprecation(frozen: &[(String, String)], kept: impl Fn(&str, &str) -> bool, rows: &[DeprecatedKey], running: (u32, u32)) -> Vec<String> {
    frozen
        .iter()
        .filter(|(file, path)| !kept(file, path))
        .filter(|(file, path)| {
            let (table, key) = path.rsplit_once('.').unwrap_or(("", path));
            !rows.iter().any(|row| row.file == file && row.table == table && row.key == key && minor(row.since) < running)
        })
        .map(|(file, path)| format!("{file}: '{path}' is gone from the format; deprecate it in DEPRECATED_KEYS first and remove it in a later minor release"))
        .collect()
}

#[test]
fn a_key_removed_from_the_format_was_deprecated_in_an_earlier_minor_release() {
    let problems = removals_without_deprecation(&frozen(), kept, DEPRECATED_KEYS, minor(env!("CARGO_PKG_VERSION")));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_removal_is_allowed_only_after_the_minor_release_that_deprecated_the_key() {
    let gone = [("ward.toml".to_owned(), "cache.size".to_owned())];
    let row = [DeprecatedKey { file: "ward.toml", table: "cache", key: "size", replacement: "max-size-mib", since: "0.14.0" }];
    let nothing = |_: &str, _: &str| false;
    assert_eq!(removals_without_deprecation(&gone, nothing, &[], (0, 15)).len(), 1);
    assert_eq!(removals_without_deprecation(&gone, nothing, &row, (0, 14)).len(), 1, "removed in the release that deprecated it");
    assert!(removals_without_deprecation(&gone, nothing, &row, (0, 15)).is_empty());
    assert!(removals_without_deprecation(&gone, |_, _| true, &[], (0, 15)).is_empty());
}

#[test]
fn every_deprecated_key_names_a_replacement_the_format_has_and_a_release_that_exists() {
    for row in DEPRECATED_KEYS {
        assert!(minor(row.since) >= (0, 14), "{row:?}: deprecated before the freeze");
        if !row.table.contains('*') {
            let place = if row.table.is_empty() { String::new() } else { format!("{}.", row.table) };
            assert!(kept(row.file, &format!("{place}{}", row.replacement)), "{row:?}: the replacement is not a key of the format");
        }
    }
}

#[test]
fn the_ward_toml_reader_rejects_a_key_it_never_had() {
    assert!(!ward_toml_accepts("never-existed"));
    assert!(!ward_toml_accepts("cache.never-existed"));
    assert!(ward_toml_accepts("max-findings"));
}
