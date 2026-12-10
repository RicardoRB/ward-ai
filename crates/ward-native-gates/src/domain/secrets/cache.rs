//! The result cache of the secret rules: one entry per file, under the hash of the engine version,
//! every rule with its options and the file's path and text, so a changed file, rule or option
//! runs again. Only a run that finished every rule on the file is stored.

use super::allowlist::Allowlist;
use super::rule::{SecretMatch, SecretRule};
use super::TextFile;
use sha2::{Digest, Sha256};

/// Where the entries are kept; a failed write only costs the cache.
pub trait ResultCache {
    fn read(&self, key: &str) -> Option<String>;
    fn write(&self, key: &str, value: &str);
}

/// Hashes the engine version, the global allowlists and each rule with its options (the rules are
/// hashed in id order, so the order they were listed in does not change the hash).
#[must_use]
pub fn rule_set_digest(rules: &[SecretRule], global: &[Allowlist]) -> String {
    let mut sorted: Vec<&SecretRule> = rules.iter().collect();
    sorted.sort_by(|left, right| left.id.cmp(&right.id));
    let mut parts = vec![env!("CARGO_PKG_VERSION").to_owned(), format!("{global:?}")];
    parts.extend(sorted.into_iter().map(|rule| format!("{rule:?}")));
    digest(&parts)
}

/// Hashes the rule set and the path and full text of a file.
#[must_use]
pub fn file_key(rule_set: &str, file: &TextFile) -> String {
    digest(&["secrets".to_owned(), rule_set.to_owned(), file.path.clone(), file.text.clone()])
}

/// Each part goes in behind its length, so no two part lists share a digest.
fn digest(parts: &[String]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(format!("{}:", part.len()).as_bytes());
        hash.update(part.as_bytes());
    }
    hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `[[rule, line, column], …]`.
#[must_use]
pub fn encode(hits: &[(String, SecretMatch)]) -> String {
    let rows: Vec<serde_json::Value> = hits.iter().map(|(rule, found)| serde_json::json!([rule, found.line, found.column])).collect();
    serde_json::Value::Array(rows).to_string()
}

/// The hits of an entry, or `None` when it is not one this engine wrote.
#[must_use]
pub fn decode(text: &str) -> Option<Vec<(String, SecretMatch)>> {
    let serde_json::Value::Array(rows) = serde_json::from_str(text).ok()? else { return None };
    rows.iter().map(row).collect()
}

fn row(value: &serde_json::Value) -> Option<(String, SecretMatch)> {
    let [rule, line, column] = value.as_array()?.as_slice() else { return None };
    let number = |value: &serde_json::Value| value.as_u64().and_then(|n| u32::try_from(n).ok());
    Some((rule.as_str()?.to_owned(), SecretMatch { line: number(line)?, column: number(column)? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_round_trips_and_a_foreign_one_is_refused() {
        let hits = vec![("ward:secrets/t".to_owned(), SecretMatch { line: 3, column: 7 })];
        assert_eq!(decode(&encode(&hits)), Some(hits));
        assert_eq!(decode("[]"), Some(Vec::new()));
        assert_eq!(decode("{}"), None);
        assert_eq!(decode("[[\"r\",1]]"), None);
        assert_eq!(decode("[[\"r\",-1,2]]"), None);
    }

    #[test]
    fn the_key_changes_with_the_path_the_text_and_the_rule_set() {
        let file = |path: &str, text: &str| TextFile { path: path.to_owned(), text: text.to_owned() };
        let base = file_key("set", &file("a", "x"));
        assert_ne!(base, file_key("set", &file("b", "x")));
        assert_ne!(base, file_key("set", &file("a", "y")));
        assert_ne!(base, file_key("other", &file("a", "x")));
        assert_ne!(file_key("set", &file("ab", "c")), file_key("set", &file("a", "bc")));
    }
}
