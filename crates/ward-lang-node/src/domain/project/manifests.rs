//! The package manifests of a project, by directory, and the packages installed under its
//! `node_modules`, for the dependency checks of dead code.

use super::manifest::{NodeManifest, Value};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::ProjectFiles;

const MANIFEST: &str = "package.json";
const NODE_MODULES: &str = "node_modules/";
const SCRIPTS: &str = "scripts";
const BIN: &str = "bin";
const LINT_STAGED: &str = "lint-staged";

/// The dependency sections of a manifest.
pub const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];

/// A parsed `package.json`: its path, its directory, and the parsed manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// The project-relative path of the file.
    pub path: String,
    /// The directory of the file, empty at the root.
    pub directory: String,
    /// The parsed file.
    pub manifest: NodeManifest,
}

/// The manifests of the project by directory; a file that does not parse is absent.
#[must_use]
pub fn by_directory(files: &ProjectFiles) -> BTreeMap<String, Manifest> {
    files
        .paths()
        .filter(|path| is_manifest(path))
        .filter_map(|path| parsed(files, path))
        .map(|found| (found.directory.clone(), found))
        .collect()
}

fn parsed(files: &ProjectFiles, path: &str) -> Option<Manifest> {
    let manifest = NodeManifest::parse(files.text(path)?)?;
    Some(Manifest {
        path: path.to_owned(),
        directory: directory_of(path).to_owned(),
        manifest,
    })
}

/// Whether `path` is a `package.json` of the project, not of an installed package.
#[must_use]
pub fn is_package_manifest(path: &str) -> bool {
    path == MANIFEST || path.ends_with(&format!("/{MANIFEST}"))
}

fn is_manifest(path: &str) -> bool {
    is_package_manifest(path) && !path.contains(NODE_MODULES)
}

/// The manifest of the nearest directory at or above `path`.
#[must_use]
pub fn nearest<'m, T>(path: &str, by_directory: &'m BTreeMap<String, T>) -> Option<&'m T> {
    nearest_entry(path, by_directory).map(|(_, found)| found)
}

/// The nearest directory at or above `path` that has a manifest, with that manifest.
#[must_use]
pub fn nearest_entry<'m, T>(
    path: &str,
    by_directory: &'m BTreeMap<String, T>,
) -> Option<(&'m String, &'m T)> {
    let mut directory = directory_of(path);
    loop {
        if let Some(found) = by_directory.get_key_value(directory) {
            return Some(found);
        }
        if directory.is_empty() {
            return None;
        }
        directory = directory_of(directory);
    }
}

/// The names that the given sections of a manifest declare.
#[must_use]
pub fn names(manifest: &NodeManifest, sections: &[&str]) -> BTreeSet<String> {
    sections
        .iter()
        .flat_map(|section| manifest.entries(section))
        .map(|entry| entry.key.clone())
        .collect()
}

/// The string values of the members of a manifest's section, such as scripts.
#[must_use]
pub fn texts<'m>(manifest: &'m NodeManifest, section: &str) -> Vec<&'m str> {
    manifest
        .entries(section)
        .iter()
        .filter_map(|entry| match &entry.value {
            Value::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The string values of a manifest's scripts.
#[must_use]
pub fn scripts(manifest: &NodeManifest) -> Vec<&str> {
    texts(manifest, SCRIPTS)
}

/// The command lines of a manifest: its scripts, and the commands of its `lint-staged` key.
#[must_use]
pub fn command_lines(manifest: &NodeManifest) -> Vec<String> {
    let staged = manifest.member(LINT_STAGED).map(|member| member.value.text_leaves()).unwrap_or_default();
    scripts(manifest).into_iter().map(str::to_owned).chain(staged).collect()
}

/// The directory of a path, empty at the root.
#[must_use]
pub fn directory_of(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..slash])
}

/// The installed packages whose manifests the project carries, by package name, read from
/// `node_modules/<name>/package.json` at the root only.
#[must_use]
pub fn installed(files: &ProjectFiles) -> BTreeMap<String, Manifest> {
    files
        .paths()
        .filter_map(|path| installed_name(path).map(|name| (path, name)))
        .filter_map(|(path, name)| installed_at(files, path, name))
        .collect()
}

/// The package name of `node_modules/((@scope/)?name)/package.json`.
fn installed_name(path: &str) -> Option<&str> {
    let name = path
        .strip_prefix(NODE_MODULES)?
        .strip_suffix(&format!("/{MANIFEST}"))?;
    let parts: Vec<&str> = name.split('/').collect();
    let valid = match parts.as_slice() {
        [scope, package] => scope.starts_with('@') && scope.len() > 1 && !package.is_empty(),
        [package] => !package.is_empty(),
        _ => false,
    };
    valid.then_some(name)
}

fn installed_at(files: &ProjectFiles, path: &str, name: &str) -> Option<(String, Manifest)> {
    let directory = &path[..path.len() - MANIFEST.len() - 1];
    let manifest = NodeManifest::parse(files.text(path)?)?;
    let found = Manifest {
        path: path.to_owned(),
        directory: directory.to_owned(),
        manifest,
    };
    Some((name.to_owned(), found))
}

/// The command names a package's `bin` field installs: its name, or the keys of an object.
#[must_use]
pub fn binary_names(package_name: &str, manifest: &NodeManifest) -> Vec<String> {
    match manifest.member(BIN).map(|bin| &bin.value) {
        Some(Value::Text(_)) => {
            let name = package_name.rsplit('/').next().unwrap_or(package_name);
            vec![name.to_owned()]
        }
        Some(Value::Object(members)) => members.iter().map(|m| m.key.clone()).collect(),
        _ => Vec::new(),
    }
}

/// The package that installs each command, from the installed packages' `bin` fields.
#[must_use]
pub fn binary_providers(installed: &BTreeMap<String, Manifest>) -> BTreeMap<String, String> {
    let mut providers = BTreeMap::new();
    for (name, owner) in installed {
        for command in binary_names(name, &owner.manifest) {
            providers.insert(command, name.clone());
        }
    }
    providers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(entries: &[(&str, &str)]) -> ProjectFiles {
        ProjectFiles::new(
            entries
                .iter()
                .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn manifests_by_directory_skip_installed_and_malformed_files() {
        let project = files(&[
            ("package.json", "{}"),
            ("packages/a/package.json", "{\"name\": \"a\"}"),
            ("packages/b/package.json", "{"),
            ("node_modules/x/package.json", "{}"),
        ]);
        let found = by_directory(&project);
        assert_eq!(found.keys().collect::<Vec<_>>(), ["", "packages/a"]);
        assert_eq!(
            nearest("packages/a/src/x.ts", &found).map(|m| m.path.as_str()),
            Some("packages/a/package.json")
        );
        assert_eq!(
            nearest("packages/b/x.ts", &found).map(|m| m.path.as_str()),
            Some("package.json")
        );
    }

    #[test]
    fn installed_packages_and_the_commands_they_install() {
        let project = files(&[
            (
                "node_modules/eslint/package.json",
                "{\"bin\": {\"eslint\": \"x\"}}",
            ),
            (
                "node_modules/@scope/tool/package.json",
                "{\"bin\": \"cli.js\"}",
            ),
            ("node_modules/eslint/lib/package.json", "{}"),
            ("package.json", "{}"),
        ]);
        let installed = installed(&project);
        assert_eq!(
            installed.keys().collect::<Vec<_>>(),
            ["@scope/tool", "eslint"]
        );
        let providers = binary_providers(&installed);
        assert_eq!(
            providers.get("tool").map(String::as_str),
            Some("@scope/tool")
        );
        assert_eq!(providers.get("eslint").map(String::as_str), Some("eslint"));
    }
}
