//! The crates of a project and what each one depends on, read from the `Cargo.toml` files Ward
//! already holds. Nothing here runs `cargo`: a dependency is known only when it is a path
//! dependency (or a workspace one that names a path), and any other crate stays unresolved, so the
//! facts that depend on it are unknown and the rules stay silent.
use std::collections::BTreeMap;

/// One package of the project.
#[derive(Debug, Clone)]
pub(super) struct Package {
    /// The crate name, with `-` as `_`.
    pub name: String,
    /// The directory of the manifest, relative to the project root (empty for the root).
    pub directory: String,
    pub edition: String,
    /// The path dependencies: the name the code uses and the directory of the package.
    pub dependencies: Vec<(String, String)>,
    /// The path dependencies that only tests, benches and examples see.
    pub dev_dependencies: Vec<(String, String)>,
    /// Whether the package is of the 2015 edition, which finds targets by other rules.
    pub edition_2015: bool,
    /// The manifest itself, which declares the targets.
    pub manifest: toml::Table,
}

impl Package {
    /// The one crate folder of loose files with no manifest.
    pub(super) fn loose() -> Package {
        Package { name: "project".to_owned(), directory: String::new(), edition: "2021".to_owned(), dependencies: Vec::new(), dev_dependencies: Vec::new(), edition_2015: false, manifest: toml::Table::new() }
    }
}

/// The packages of `files`, which map manifest paths to their text.
pub(super) fn packages(files: &BTreeMap<String, String>) -> Vec<Package> {
    let manifests: Vec<(String, toml::Table)> = files
        .iter()
        .filter(|(path, _)| path.as_str() == "Cargo.toml" || path.ends_with("/Cargo.toml"))
        .filter_map(|(path, text)| {
            let directory = path.strip_suffix("Cargo.toml")?.trim_end_matches('/').to_owned();
            Some((directory, text.parse::<toml::Table>().ok()?))
        })
        .collect();
    let workspace_edition = manifests.iter().find_map(|(_, m)| text_at(m, &["workspace", "package", "edition"]));
    let workspace_paths: BTreeMap<String, String> = manifests
        .iter()
        .filter_map(|(directory, m)| m.get("workspace")?.get("dependencies")?.as_table().map(|t| (directory, t)))
        .flat_map(|(directory, table)| table.iter().filter_map(move |(name, value)| Some((name.clone(), join(directory, value.get("path")?.as_str()?)))))
        .collect();
    let found: Vec<Package> = manifests.iter().filter_map(|(directory, manifest)| package(directory, manifest, workspace_edition.as_deref(), &workspace_paths)).collect();
    // Loose files with no manifest are one crate at the root.
    if found.is_empty() {
        return vec![Package::loose()];
    }
    found
}

/// The package of the manifest in `directory`; none for a manifest that declares no package.
fn package(directory: &str, manifest: &toml::Table, workspace_edition: Option<&str>, workspace_paths: &BTreeMap<String, String>) -> Option<Package> {
    let name = text_at(manifest, &["package", "name"])?.replace('-', "_");
    let own = text_at(manifest, &["package", "edition"]);
    // Cargo reads a manifest with no edition at all as 2015.
    let written = manifest.get("package").is_some_and(|package| package.get("edition").is_some());
    let edition_2015 = !written || own.as_deref().or(workspace_edition) == Some("2015");
    let edition = own.or_else(|| workspace_edition.map(str::to_owned)).unwrap_or_else(|| "2021".to_owned());
    let paths = |table: &str| {
        manifest
            .get(table)
            .and_then(|d| d.as_table())
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| {
                let path = value.get("path").and_then(|p| p.as_str()).map(|p| join(directory, p)).or_else(|| {
                    value.get("workspace").and_then(toml::Value::as_bool).filter(|w| *w).and_then(|_| workspace_paths.get(key).cloned())
                })?;
                Some((key.replace('-', "_"), path))
            })
            .collect()
    };
    Some(Package { name, directory: directory.to_owned(), edition, dependencies: paths("dependencies"), dev_dependencies: paths("dev-dependencies"), edition_2015, manifest: manifest.clone() })
}

fn text_at(table: &toml::Table, path: &[&str]) -> Option<String> {
    let mut value = table.get(*path.first()?)?;
    for key in &path[1..] {
        value = value.get(*key)?;
    }
    value.as_str().map(str::to_owned)
}

/// `relative` below `directory`, with `.` and `..` folded.
fn join(directory: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = directory.split('/').filter(|p| !p.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// `relative` below `base` with `.` and `..` folded; none when it is absolute or leaves the project.
pub(super) fn within(base: &str, relative: &str) -> Option<String> {
    let relative = relative.replace('\\', "/");
    if relative.starts_with('/') || relative.contains(':') {
        return None;
    }
    folded(base, &relative)
}

/// `relative` below `base` with `.` and `..` folded; none when it leaves the project.
pub(super) fn folded(base: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in base.split('/').chain(relative.split('/')) {
        match part {
            "." | "" => {}
            ".." => drop(parts.pop()?),
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}
