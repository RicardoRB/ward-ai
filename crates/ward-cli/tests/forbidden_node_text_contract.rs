//! Contract of #1032: a rule matches the syntax tree, not the text of the code. A bundled rule whose
//! body is a `forbidden-node` check with a `*-text` regex is listed, with a reason, in
//! `testdata/catalog/forbidden-node-text-allowlist.txt`, and the list holds no other rule.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn toml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            toml_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "toml") && !path.to_string_lossy().contains("semgrep") {
            out.push(path);
        }
    }
}

fn text_rules() -> BTreeSet<String> {
    let mut files = Vec::new();
    for krate in fs::read_dir(workspace().join("crates")).expect("crates").flatten() {
        toml_files(&krate.path().join("resources/rules"), &mut files);
    }
    let mut ids = BTreeSet::new();
    for file in files {
        let doc: toml::Table = fs::read_to_string(&file).expect("rule file").parse().expect("rule file is TOML");
        for rule in doc.get("rules").and_then(toml::Value::as_array).into_iter().flatten() {
            let Some(body) = rule.get("body").and_then(toml::Value::as_str) else { continue };
            let Ok(body) = body.parse::<toml::Table>() else { continue };
            let uses_text = body.get("check").and_then(toml::Value::as_str) == Some("forbidden-node")
                && body.iter().any(|(key, value)| key.ends_with("text") && value.is_str());
            if let (true, Some(id)) = (uses_text, rule.get("id").and_then(toml::Value::as_str)) {
                ids.insert(id.to_owned());
            }
        }
    }
    ids
}

fn allowlist() -> BTreeMap<String, String> {
    let text = fs::read_to_string(workspace().join("testdata/catalog/forbidden-node-text-allowlist.txt")).expect("allowlist");
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (id, reason) = line.split_once('|').unwrap_or((line, ""));
            (id.trim().to_owned(), reason.trim().to_owned())
        })
        .collect()
}

#[test]
fn every_forbidden_node_text_rule_is_allowlisted_with_a_reason() {
    let allowed = allowlist();
    let missing: Vec<_> = text_rules().into_iter().filter(|id| !allowed.contains_key(id)).collect();
    assert!(missing.is_empty(), "rules match node text without an allowlist entry; match the syntax tree instead: {missing:?}");
    let blank: Vec<_> = allowed.iter().filter(|(_, reason)| reason.is_empty()).map(|(id, _)| id).collect();
    assert!(blank.is_empty(), "allowlist entries without a reason: {blank:?}");
}

#[test]
fn the_allowlist_holds_only_rules_that_still_match_node_text() {
    let used = text_rules();
    let stale: Vec<_> = allowlist().into_keys().filter(|id| !used.contains(id)).collect();
    assert!(stale.is_empty(), "remove from the allowlist, these rules no longer match node text: {stale:?}");
}
