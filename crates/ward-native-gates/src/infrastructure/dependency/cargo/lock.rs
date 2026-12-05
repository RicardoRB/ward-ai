//! `Cargo.lock`: registry and git packages with their requirements; local packages are only named.

use crate::domain::dependency::{Ecosystem, PackageId};
use std::collections::{BTreeSet, HashMap, HashSet};
use toml::{Table, Value};

#[derive(Debug, Clone)]
pub struct Locked {
    pub released: bool,
    pub requires: BTreeSet<PackageId>,
}

#[derive(Debug)]
pub struct CargoLockfile {
    pub packages: HashMap<PackageId, Locked>,
    /// Normalized crate name to the locked versions.
    pub by_name: HashMap<String, Vec<PackageId>>,
    /// Normalized names of the packages that have no source: the workspace's own crates.
    pub local: HashSet<String>,
}

pub fn crate_id(name: &str, version: &str) -> PackageId {
    PackageId::new(Ecosystem::CratesIo, name, version)
}

/// Cargo treats `_` and `-` in crate names as the same.
pub fn normalize(name: &str) -> String {
    name.to_lowercase().replace('_', "-")
}

pub fn read(text: &str) -> Result<CargoLockfile, String> {
    let parsed: Table = text.parse().map_err(|_| "it is not valid TOML".to_owned())?;
    let tables: Vec<&Table> = parsed.get("package").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table).collect();
    let mut sourced: Vec<(PackageId, &Table)> = Vec::new();
    let mut local = HashSet::new();
    for table in tables {
        let id = id(table)?;
        if table.get("source").and_then(Value::as_str).is_some() {
            sourced.retain(|(own, _)| *own != id);
            sourced.push((id, table));
        } else {
            local.insert(normalize(&id.name));
        }
    }
    let mut by_name: HashMap<String, Vec<PackageId>> = HashMap::new();
    for (id, _) in &sourced {
        by_name.entry(normalize(&id.name)).or_default().push(id.clone());
    }
    let packages = sourced.iter().map(|(id, table)| (id.clone(), locked(table, &by_name))).collect();
    Ok(CargoLockfile { packages, by_name, local })
}

fn id(table: &Table) -> Result<PackageId, String> {
    match (table.get("name").and_then(Value::as_str), table.get("version").and_then(Value::as_str)) {
        (Some(name), Some(version)) => Ok(crate_id(name, version)),
        _ => Err("a package has no name or version".to_owned()),
    }
}

fn locked(table: &Table, by_name: &HashMap<String, Vec<PackageId>>) -> Locked {
    let requires = table.get("dependencies").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).flat_map(|entry| resolve(entry, by_name)).collect();
    let released = !table.get("source").and_then(Value::as_str).is_some_and(|source| source.starts_with("git+"));
    Locked { released, requires }
}

/// `name` or `name version` (or `name version (source)`) of a dependency entry.
fn resolve(entry: &str, by_name: &HashMap<String, Vec<PackageId>>) -> Vec<PackageId> {
    let mut parts = entry.split(' ');
    let candidates = by_name.get(&normalize(parts.next().unwrap_or(""))).cloned().unwrap_or_default();
    match parts.next() {
        None => candidates,
        Some(version) => candidates.into_iter().filter(|id| id.version == version).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"
[[package]]
name = "app"
version = "0.1.0"
dependencies = ["serde_core", "dup 1.0.0", "git-dep"]
[[package]]
name = "serde_core"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = ["dup 2.0.0", "missing"]
[[package]]
name = "dup"
version = "1.0.0"
source = "registry+x"
[[package]]
name = "dup"
version = "2.0.0"
source = "registry+x"
[[package]]
name = "git-dep"
version = "0.2.0"
source = "git+https://x/y#abc"
dependencies = ["dup"]
"#;

    #[test]
    fn packages_requirements_and_release_flags_are_read() {
        let lock = read(LOCK).unwrap();
        assert!(lock.local.contains("app") && lock.packages.len() == 4);
        assert_eq!(lock.by_name["serde-core"], [crate_id("serde_core", "1.0.0")]);
        assert_eq!(lock.packages[&crate_id("serde_core", "1.0.0")].requires, BTreeSet::from([crate_id("dup", "2.0.0")]));
        assert_eq!(lock.packages[&crate_id("git-dep", "0.2.0")].requires.len(), 2);
        assert!(lock.packages[&crate_id("dup", "1.0.0")].released && !lock.packages[&crate_id("git-dep", "0.2.0")].released);
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(read("[").unwrap_err(), "it is not valid TOML");
        assert_eq!(read("[[package]]\nname = \"x\"").unwrap_err(), "a package has no name or version");
    }

    #[test]
    fn names_are_compared_without_case_or_underscores() {
        assert_eq!(normalize("Proc_Macro2"), "proc-macro2");
    }
}
