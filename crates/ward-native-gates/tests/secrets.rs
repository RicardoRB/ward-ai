//! Every rule of the bundled `secrets.toml` against its fixtures: `violating.*` reports exactly the
//! lines of `expected.txt`, `passing.*` reports nothing.

mod paths;

use std::fs;
use ward_native_gates::domain::secrets::TextFile;
use ward_native_gates::infrastructure::secrets::bundled_rules;

fn fixture(folder: &std::path::Path, prefix: &str) -> Option<TextFile> {
    let entry = fs::read_dir(folder).ok()?.flatten().find(|entry| entry.file_name().to_string_lossy().starts_with(prefix))?;
    let text = fs::read_to_string(entry.path()).ok()?;
    Some(TextFile { path: entry.file_name().to_string_lossy().into_owned(), text })
}

#[test]
fn every_rule_reports_its_expected_positions_and_stays_silent_on_the_passing_file() {
    let root = paths::fixtures_root().join("rules/secrets");
    let (rules, global) = bundled_rules().expect("bundled rules load");
    let mut checked = 0;
    let mut problems = Vec::new();
    for rule in &rules {
        let folder = root.join(rule.id.trim_start_matches("ward:secrets/"));
        let (Some(violating), Some(passing)) = (fixture(&folder, "violating."), fixture(&folder, "passing.")) else { continue };
        let expected = fs::read_to_string(folder.join("expected.txt")).unwrap_or_default();
        let found: Vec<String> = rule.matches(&violating, &global).iter().map(|found| format!("{}:{}", found.line, found.column)).collect();
        if found.join("\n") != expected.trim_end() {
            problems.push(format!("{}: expected {:?}, found {found:?}", rule.id, expected.trim_end()));
        }
        if !rule.matches(&passing, &global).is_empty() {
            problems.push(format!("{}: reports its passing file", rule.id));
        }
        checked += 1;
    }
    assert!(problems.is_empty(), "{} of {checked} rules differ:\n{}", problems.len(), problems.join("\n"));
    assert!(checked > 200, "only {checked} rules had fixtures");
}
