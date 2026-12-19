//! The opt-in lists of `presets/opt-in`: a listed rule is bundled and in no preset.
use crate::infrastructure::analysis::rule_reference::{definitions, read, testdata};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

/// The opt-in lists of `presets/opt-in/<language>.txt`, one per language, as (language, text).
fn opt_in_files() -> Vec<(String, String)> {
    let directory = testdata().join("presets/opt-in");
    let mut files: Vec<(String, String)> = fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("{}: {e}", directory.display()))
        .map(|entry| entry.expect("opt-in entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
        .map(|path| (path.file_stem().expect("stem").to_string_lossy().into_owned(), read(&path)))
        .collect();
    files.sort();
    files
}

#[test]
fn every_listed_opt_in_rule_is_a_bundled_rule_in_no_preset() {
    let by_id: BTreeMap<String, bool> =
        definitions().iter().map(|rule| (rule.id().to_owned(), rule.presets().is_empty())).collect();
    let stale: Vec<String> = opt_in_files()
        .into_iter()
        .flat_map(|(_, text)| text.lines().filter(|line| line.starts_with("ward:")).map(str::to_owned).collect::<Vec<_>>())
        .filter(|id| by_id.get(id) != Some(&true))
        .collect();
    assert!(stale.is_empty(), "listed as opt-in but unknown or in a preset: {stale:#?}");
}

pub(super) fn opt_in_only() -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (language, text) in opt_in_files() {
        for id in text.lines().filter(|line| line.starts_with("ward:")) {
            assert!(id.starts_with(&format!("ward:{language}/")), "{id} is listed in opt-in/{language}.txt");
            assert!(ids.insert(id.to_owned()), "{id} is listed twice as opt-in");
        }
    }
    let dropped = read(&testdata().join("presets/duplicates-dropped.txt"));
    ids.extend(
        dropped
            .lines()
            .filter(|line| line.starts_with("ward:"))
            .map(|line| line.split(" | ").next().unwrap_or(line).to_owned()),
    );
    ids
}
