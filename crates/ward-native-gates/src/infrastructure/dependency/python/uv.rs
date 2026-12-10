//! `uv.lock`: registry packages are the inventory; workspace members and virtual projects are
//! only passed through, and each member's own declarations are its direct dependencies.

use super::lock::{pypi, PythonLock, Resolved};
use super::names::normalize;
use crate::domain::dependency::PackageId;
use crate::infrastructure::dependency::locked::Collector;
use std::collections::{BTreeSet, HashMap, HashSet};
use toml::{Table, Value};

const DEPENDENCIES: &str = "dependencies";
const OPTIONAL: &str = "optional-dependencies";
const SUPPORTED: i64 = 1;

struct Entry<'a> {
    name: String,
    version: String,
    member: bool,
    registry: bool,
    table: &'a Table,
}

impl Entry<'_> {
    fn id(&self) -> PackageId {
        pypi(&self.name, &self.version)
    }
}

struct Packages<'a> {
    order: Vec<String>,
    by_name: HashMap<String, Vec<Entry<'a>>>,
}

pub fn read(text: &str) -> Result<PythonLock, String> {
    let parsed: Table = text.parse().map_err(|_| "it is not valid TOML".to_owned())?;
    match parsed.get("version").and_then(Value::as_integer) {
        Some(SUPPORTED) => {}
        other => return Err(format!("unsupported lock version {}", other.map_or_else(|| "null".to_owned(), |number| number.to_string()))),
    }
    let mut packages = Packages { order: Vec::new(), by_name: HashMap::new() };
    for table in parsed.get("package").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table) {
        packages.add(table)?;
    }
    Ok(packages.to_lock())
}

fn tables(value: Option<&Value>) -> impl Iterator<Item = &Table> {
    value.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_table)
}

fn text<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key).and_then(Value::as_str)
}

impl<'a> Packages<'a> {
    fn add(&mut self, table: &'a Table) -> Result<(), String> {
        let name = text(table, "name").ok_or_else(|| "a package has no name".to_owned())?;
        let source = table.get("source").and_then(Value::as_table);
        let has = |key: &str| source.is_some_and(|source| source.contains_key(key));
        let version = text(table, "version");
        let entry = Entry {
            name: normalize(name),
            version: version.unwrap_or_default().to_owned(),
            member: has("editable") || has("virtual") || version.is_none(),
            registry: has("registry"),
            table,
        };
        if !self.by_name.contains_key(&entry.name) {
            self.order.push(entry.name.clone());
        }
        self.by_name.entry(entry.name.clone()).or_default().push(entry);
        Ok(())
    }

    fn to_lock(&self) -> PythonLock {
        let mut collector = Collector::default();
        let mut directs = HashMap::new();
        for entry in self.order.iter().flat_map(|name| &self.by_name[name]) {
            if entry.member {
                directs.insert(entry.name.clone(), self.directs_of(entry));
            } else {
                collector.add(entry.id(), entry.registry, self.required(entry));
            }
        }
        PythonLock { packages: collector.packages(), directs }
    }

    fn required(&self, entry: &Entry) -> BTreeSet<PackageId> {
        self.refs(entry.table, true).into_iter().flat_map(|reference| self.real(reference, &mut HashSet::new())).collect()
    }

    fn directs_of(&self, module: &Entry) -> HashMap<String, Resolved> {
        let mut directs = HashMap::new();
        for reference in self.refs(module.table, false) {
            if let Some(target) = self.target(reference) {
                let name = normalize(text(reference, "name").unwrap_or_default());
                directs.insert(name, Resolved { ids: self.real(reference, &mut HashSet::new()), member: target.member });
            }
        }
        directs
    }

    /// The registry packages a reference stands for, looking through workspace members.
    fn real(&self, reference: &Table, visited: &mut HashSet<String>) -> Vec<PackageId> {
        let Some(target) = self.target(reference) else { return Vec::new() };
        if !target.member {
            return vec![target.id()];
        }
        if !visited.insert(target.name.clone()) {
            return Vec::new();
        }
        self.refs(target.table, true).into_iter().flat_map(|next| self.real(next, visited)).collect()
    }

    fn refs<'t>(&'t self, table: &'t Table, default_only: bool) -> Vec<&'t Table> {
        let mut refs = Vec::new();
        for reference in tables(table.get(DEPENDENCIES)) {
            refs.push(reference);
            if default_only {
                refs.extend(self.requested_extras(reference));
            }
        }
        if !default_only {
            for section in [OPTIONAL, "dev-dependencies"] {
                for group in table.get(section).and_then(Value::as_table).into_iter().flat_map(Table::values) {
                    refs.extend(tables(Some(group)));
                }
            }
        }
        refs
    }

    fn requested_extras<'t>(&'t self, reference: &'t Table) -> Vec<&'t Table> {
        let optional = self.target(reference).and_then(|target| target.table.get(OPTIONAL)).and_then(Value::as_table);
        let (Some(optional), Some(Value::Array(requested))) = (optional, reference.get("extra")) else { return Vec::new() };
        requested.iter().filter_map(Value::as_str).flat_map(|extra| tables(optional.get(extra))).collect()
    }

    fn target(&self, reference: &Table) -> Option<&Entry<'a>> {
        let candidates = self.by_name.get(&normalize(text(reference, "name").unwrap_or("null")))?;
        let version = text(reference, "version");
        candidates.iter().find(|entry| version.is_none_or(|wanted| entry.version == wanted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"
version = 1
[[package]]
name = "app"
version = "0.1"
source = { virtual = "." }
dependencies = [{ name = "core" }, { name = "lib", extra = ["fast"] }, { name = "ghost" }]
[package.optional-dependencies]
cli = [{ name = "click" }]
[package.dev-dependencies]
dev = [{ name = "ruff" }]
[[package]]
name = "core"
version = "0.1"
source = { editable = "core" }
dependencies = [{ name = "lib" }, { name = "app" }]
[[package]]
name = "lib"
version = "1.0"
source = { registry = "https://pypi.org/simple" }
dependencies = [{ name = "click", version = "8.0" }]
[package.optional-dependencies]
fast = [{ name = "speed" }]
[[package]]
name = "lib"
version = "2.0"
source = { git = "https://x/lib" }
[[package]]
name = "click"
version = "8.0"
source = { registry = "https://pypi.org/simple" }
[[package]]
name = "speed"
version = "1"
source = { registry = "https://pypi.org/simple" }
[[package]]
name = "ruff"
version = "0.1"
source = { registry = "https://pypi.org/simple" }
"#;

    fn names(ids: &[PackageId]) -> Vec<String> {
        let mut names: Vec<String> = ids.iter().map(ToString::to_string).collect();
        names.sort();
        names
    }

    #[test]
    fn members_pass_through_and_extras_are_followed() {
        let lock = read(LOCK).unwrap();
        let app = &lock.directs["app"];
        assert!(app["core"].member && !app["lib"].member && !app["click"].member);
        assert_eq!(names(&app["core"].ids), ["pypi:lib:1.0", "pypi:lib:1.0", "pypi:speed:1"]);
        assert!(!app.contains_key("ghost"));
        assert_eq!(names(&app["ruff"].ids), ["pypi:ruff:0.1"]);
        let lib = &lock.packages[&pypi("lib", "1.0")];
        assert!(lib.released && lib.requires.contains(&pypi("click", "8.0")));
        assert!(!lock.packages[&pypi("lib", "2.0")].released);
        assert!(!lock.packages.contains_key(&pypi("core", "0.1")));
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(read("[").unwrap_err(), "it is not valid TOML");
        assert_eq!(read("version = 2").unwrap_err(), "unsupported lock version 2");
        assert_eq!(read("").unwrap_err(), "unsupported lock version null");
        assert_eq!(read("version = 1\n[[package]]\nversion = \"1\"").unwrap_err(), "a package has no name");
    }
}
