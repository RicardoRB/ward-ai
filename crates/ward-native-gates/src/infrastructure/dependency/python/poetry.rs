//! `poetry.lock`: every locked package is a direct of the one project.

use super::lock::{pypi, PythonLock, Resolved};
use super::names::normalize;
use crate::domain::dependency::PackageId;
use crate::infrastructure::dependency::locked::Collector;
use std::collections::{BTreeSet, HashMap};
use toml::{Table, Value};

const NON_RELEASE_SOURCES: [&str; 4] = ["git", "directory", "url", "file"];

pub fn read(text: &str) -> Result<PythonLock, String> {
    let parsed: Table = text.parse().map_err(|_| "it is not valid TOML".to_owned())?;
    let version = parsed.get("metadata").and_then(Value::as_table).and_then(|metadata| metadata.get("lock-version")).and_then(Value::as_str);
    if !version.is_some_and(|text| text.starts_with("1.") || text.starts_with("2.")) {
        return Err(format!("unsupported lock-version {}", version.unwrap_or("null")));
    }
    let tables: Vec<&Table> = parsed.get("package").and_then(Value::as_array).map(|packages| packages.iter().filter_map(Value::as_table).collect()).unwrap_or_default();
    let mut by_name: HashMap<String, Vec<PackageId>> = HashMap::new();
    for table in &tables {
        by_name.entry(name_of(table)?).or_default().push(id(table)?);
    }
    let mut collector = Collector::default();
    for table in &tables {
        collector.add(id(table)?, released(table), required(table, &by_name));
    }
    let directs = by_name.into_iter().map(|(name, ids)| (name, Resolved { ids, member: false })).collect();
    Ok(PythonLock { packages: collector.packages(), directs: HashMap::from([(String::new(), directs)]) })
}

fn name_of(table: &Table) -> Result<String, String> {
    match (table.get("name").and_then(Value::as_str), table.get("version").and_then(Value::as_str)) {
        (Some(name), Some(_)) => Ok(normalize(name)),
        _ => Err("a package has no name or version".to_owned()),
    }
}

fn id(table: &Table) -> Result<PackageId, String> {
    let version = table.get("version").and_then(Value::as_str).unwrap_or_default();
    Ok(pypi(&name_of(table)?, version))
}

fn required(table: &Table, by_name: &HashMap<String, Vec<PackageId>>) -> BTreeSet<PackageId> {
    let Some(Value::Table(dependencies)) = table.get("dependencies") else { return BTreeSet::new() };
    dependencies.keys().flat_map(|name| by_name.get(&normalize(name)).into_iter().flatten().cloned()).collect()
}

fn released(table: &Table) -> bool {
    let kind = table.get("source").and_then(Value::as_table).and_then(|source| source.get("type")).and_then(Value::as_str);
    kind.is_none_or(|kind| !NON_RELEASE_SOURCES.contains(&kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"
[[package]]
name = "A_b"
version = "1.0"
[package.dependencies]
c = ">=1"
missing = "*"
[[package]]
name = "c"
version = "2.0"
[package.source]
type = "git"
[[package]]
name = "d"
version = "3.0"
[package.source]
type = "legacy"
[metadata]
lock-version = "2.1"
"#;

    #[test]
    fn packages_requirements_and_release_flags_are_read() {
        let lock = read(LOCK).unwrap();
        let a = pypi("a-b", "1.0");
        assert_eq!(lock.packages[&a].requires, BTreeSet::from([pypi("c", "2.0")]));
        assert!(lock.packages[&a].released && !lock.packages[&pypi("c", "2.0")].released && lock.packages[&pypi("d", "3.0")].released);
        assert!(!lock.directs[""]["a-b"].member);
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(read("[").unwrap_err(), "it is not valid TOML");
        assert_eq!(read("[metadata]\nlock-version = \"3.0\"").unwrap_err(), "unsupported lock-version 3.0");
        assert_eq!(read("").unwrap_err(), "unsupported lock-version null");
        assert_eq!(read("[metadata]\nlock-version = \"1.0\"\n[[package]]\nname = \"x\"").unwrap_err(), "a package has no name or version");
    }
}
