//! The bundled rules of a binary, by `ward rules list`, split into the shards the comparison runs:
//! one per language, and one each for the secret and the build policy rules, which have none.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// The shards, in the order the plan lists them.
pub const SHARDS: [&str; 12] = [
    "java", "kotlin", "typescript", "javascript", "python", "swift", "rust", "csharp", "android",
    "openapi", "secrets", "build",
];

/// The category whose losses a person has to accept.
const SECURITY: &str = "security";

/// One bundled rule of a binary.
#[derive(Clone, Debug)]
pub struct Rule {
    pub category: String,
    pub shards: Vec<String>,
}

/// Rule id to rule.
pub type Catalog = BTreeMap<String, Rule>;

/// The catalogs of the two binaries.
pub struct Catalogs {
    pub base: Catalog,
    pub head: Catalog,
}

/// The rules of one shard.
pub struct Shard {
    pub name: String,
    pub base: BTreeSet<String>,
    pub head: BTreeSet<String>,
    /// The rules of the shard that either binary calls security rules, and every secret rule.
    pub security: BTreeSet<String>,
}

impl Catalogs {
    /// The rules of the shard `name`.
    ///
    /// # Errors
    /// Fails for a name that is no shard, or a rule that no shard holds and so would not be
    /// compared.
    pub fn shard(&self, name: &str) -> Result<Shard, String> {
        if !SHARDS.contains(&name) {
            return Err(format!("unknown language {name}; one of {}", SHARDS.join(", ")));
        }
        let uncovered: Vec<&str> = [&self.base, &self.head]
            .iter()
            .flat_map(|catalog| catalog.iter())
            .filter(|(_, rule)| rule.shards.iter().any(|shard| !SHARDS.contains(&shard.as_str())))
            .map(|(id, _)| id.as_str())
            .collect();
        if !uncovered.is_empty() {
            return Err(format!("no language compares these rules: {}", uncovered.join(", ")));
        }
        Ok(Shard {
            name: name.to_owned(),
            base: ids(&self.base, name),
            head: ids(&self.head, name),
            security: security(&self.base, name).chain(security(&self.head, name)).collect(),
        })
    }

    /// Whether either binary bundles the rule.
    pub fn knows(&self, id: &str) -> bool {
        self.base.contains_key(id) || self.head.contains_key(id)
    }
}

fn ids(catalog: &Catalog, shard: &str) -> BTreeSet<String> {
    let of_shard = catalog.iter().filter(|(_, rule)| rule.shards.iter().any(|s| s == shard));
    of_shard.map(|(id, _)| id.clone()).collect()
}

fn security<'a>(catalog: &'a Catalog, shard: &'a str) -> impl Iterator<Item = String> + 'a {
    let matching = catalog.iter().filter(move |(_, rule)| {
        (shard == "secrets" || rule.category == SECURITY) && rule.shards.iter().any(|s| s == shard)
    });
    matching.map(|(id, _)| id.clone())
}

/// Asks `binary` for its rules, in an empty directory so that no configuration selects any.
pub fn read(binary: &Path, directory: &Path) -> Result<Catalog, String> {
    let output = Command::new(binary)
        .args(["rules", "list", "--format", "json"])
        .current_dir(directory)
        .output()
        .map_err(|error| format!("cannot start {}: {error}", binary.display()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{} rules list failed: {stderr}", binary.display()));
    }
    parse(&output.stdout).map_err(|error| format!("{} rules list: {error}", binary.display()))
}

fn parse(json: &[u8]) -> Result<Catalog, String> {
    let value: Value = serde_json::from_slice(json).map_err(|error| error.to_string())?;
    let rules = value["rules"].as_array().ok_or("no `rules` list")?;
    let catalog: Catalog = rules.iter().map(rule).collect::<Result<_, String>>()?;
    if catalog.is_empty() {
        return Err("no rule is bundled".to_owned());
    }
    Ok(catalog)
}

fn rule(value: &Value) -> Result<(String, Rule), String> {
    let id = value["id"].as_str().ok_or("a rule without an id")?;
    let mut shards: Vec<String> = value["languages"]
        .as_array()
        .map(|list| list.iter().filter_map(|l| l.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    if shards.is_empty() {
        // `ward:secrets/…` and `ward:build/…` read no language.
        let family = id.strip_prefix("ward:").and_then(|rest| rest.split('/').next());
        shards.push(family.unwrap_or(id).to_owned());
    }
    let category = value["category"].as_str().unwrap_or_default().to_owned();
    Ok((id.to_owned(), Rule { category, shards }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"rules":[
        {"id":"ward:java/a","languages":["java"],"category":"security"},
        {"id":"ward:java/b","languages":["java"],"category":"style"},
        {"id":"ward:secrets/key","languages":[],"category":"secrets"},
        {"id":"ward:build/pin","languages":[],"category":"build"}]}"#;

    fn catalogs(head: &str) -> Catalogs {
        Catalogs { base: parse(LIST.as_bytes()).unwrap(), head: parse(head.as_bytes()).unwrap() }
    }

    #[test]
    fn a_rule_without_a_language_belongs_to_the_shard_of_its_family() {
        let shard = catalogs(LIST).shard("secrets").unwrap();
        assert_eq!(shard.head.iter().collect::<Vec<_>>(), ["ward:secrets/key"]);
        assert!(shard.security.contains("ward:secrets/key"));
        assert_eq!(catalogs(LIST).shard("build").unwrap().base.len(), 1);
    }

    #[test]
    fn a_rule_stays_a_security_rule_when_the_change_recategorizes_it() {
        let head = LIST.replace("\"security\"", "\"style\"");
        let shard = catalogs(&head).shard("java").unwrap();
        assert_eq!(shard.security.iter().collect::<Vec<_>>(), ["ward:java/a"]);
    }

    #[test]
    fn a_rule_of_a_language_that_no_shard_compares_is_an_error() {
        let head = LIST.replace("[\"java\"],\"category\":\"style\"", "[\"cobol\"],\"category\":\"style\"");
        assert!(catalogs(&head).shard("java").err().unwrap().contains("ward:java/b"));
        assert!(catalogs(LIST).shard("cobol").is_err());
    }

    #[test]
    fn an_empty_catalog_is_an_error() {
        assert!(parse(br#"{"rules":[]}"#).is_err());
        assert!(parse(b"nonsense").is_err());
    }
}
