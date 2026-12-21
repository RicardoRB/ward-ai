//! The `license` of a Node package's `package.json` in `node_modules`: from the declaring member's
//! directory up to the project root (workspaces hoist) and in the `.pnpm` store. Yarn Plug'n'Play
//! archives are not read, so such a package is "not installed". The file counts only when its
//! `version` equals the inventory's.

use crate::domain::dependency::Dependency;
use crate::domain::license::{DeclaredEntry, DeclaredLicense, LicenseLookup, LicenseMetadata, Reason};
use crate::domain::project::Project;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const NODE_MODULES: &str = "node_modules";
const PACKAGE_JSON: &str = "package.json";

#[derive(Default)]
pub struct NodeLicenseMetadata;

impl LicenseMetadata for NodeLicenseMetadata {
    fn lookup(&self, project: &Project, module_path: &str, dependency: &Dependency) -> LicenseLookup {
        let (name, version) = (&dependency.id.name, &dependency.id.version);
        let root = project.root.as_path();
        let mut mismatch: Option<String> = None;
        let mut directory = Some(root.join(module_path));
        while let Some(current) = directory.filter(|dir| dir.starts_with(root)) {
            for candidate in candidates(&current.join(NODE_MODULES), name, version) {
                let Some(json) = read(&candidate.join(PACKAGE_JSON)) else { continue };
                let found = json.get("version").and_then(Value::as_str).unwrap_or_default();
                if found == version {
                    return declared(&json);
                }
                mismatch = Some(found.to_owned());
            }
            directory = current.parent().map(Path::to_path_buf);
        }
        match mismatch {
            None => LicenseLookup::missing(Reason::NotInstalled, &format!("{name} is not installed in node_modules")),
            Some(found) => LicenseLookup::missing(Reason::VersionMismatch, &format!("installed version {found} differs from {version}")),
        }
    }
}

fn candidates(modules: &Path, name: &str, version: &str) -> [PathBuf; 2] {
    [modules.join(name), modules.join(".pnpm").join(format!("{}@{version}", name.replace('/', "+"))).join(NODE_MODULES).join(name)]
}

fn read(file: &Path) -> Option<Value> {
    let json: Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    json.is_object().then_some(json)
}

fn declared(json: &Value) -> LicenseLookup {
    let mut entries = Vec::new();
    collect(json.get("license"), &mut entries);
    collect(json.get("licenses"), &mut entries);
    if entries.is_empty() {
        return LicenseLookup::missing(Reason::NoLicenseDeclared, "package.json declares no license");
    }
    LicenseLookup::found(DeclaredLicense::new(entries), "package-json")
}

/// Accepts the SPDX string, the legacy `{type}` object, and an array of either.
fn collect(value: Option<&Value>, entries: &mut Vec<DeclaredEntry>) {
    match value {
        Some(Value::String(text)) if !text.trim().is_empty() => entries.push(DeclaredEntry::new(text, "")),
        Some(Value::Object(map)) => {
            if let Some(kind) = map.get("type").and_then(Value::as_str) {
                entries.push(DeclaredEntry::new(kind, map.get("url").and_then(Value::as_str).unwrap_or_default()));
            }
        }
        Some(Value::Array(items)) => items.iter().for_each(|item| collect(Some(item), entries)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem};
    use crate::domain::test_support::dependency;
    use crate::domain::project::BuildTool;

    fn lookup(root: &Path, module: &str, name: &str, version: &str) -> LicenseLookup {
        let project = Project::new(root.to_path_buf(), BuildTool::Npm, false);
        NodeLicenseMetadata.lookup(&project, module, &dependency(Ecosystem::Npm, name, version, DependencyScope::Runtime, true))
    }

    fn package(root: &Path, dir: &str, json: &str) {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join(PACKAGE_JSON), json).unwrap();
    }

    #[test]
    fn reads_strings_legacy_objects_hoisted_and_pnpm_copies_and_names_what_is_missing() {
        let root = std::env::temp_dir().join(format!("ward-node-license-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        package(&root, "node_modules/a", r#"{"version":"1.0.0","license":"MIT"}"#);
        package(&root, "node_modules/b", r#"{"version":"1.0.0","licenses":[{"type":"ISC","url":"u"},"MIT"]}"#);
        package(&root, "node_modules/c", r#"{"version":"1.0.0"}"#);
        package(&root, "node_modules/.pnpm/@s+d@2.0.0/node_modules/@s/d", r#"{"version":"2.0.0","license":{"type":"BSD-3-Clause"}}"#);
        assert_eq!(lookup(&root, "packages/app", "a", "1.0.0").license.unwrap().describe(), "MIT");
        assert_eq!(lookup(&root, "", "b", "1.0.0").license.unwrap().describe(), "ISC | MIT");
        assert_eq!(lookup(&root, "", "@s/d", "2.0.0").license.unwrap().describe(), "BSD-3-Clause");
        assert_eq!(lookup(&root, "", "c", "1.0.0").reason, Some(Reason::NoLicenseDeclared));
        let mismatch = lookup(&root, "", "a", "2.0.0");
        assert_eq!((mismatch.reason, mismatch.detail.as_str()), (Some(Reason::VersionMismatch), "installed version 1.0.0 differs from 2.0.0"));
        let absent = lookup(&root, "", "z", "1.0.0");
        assert_eq!((absent.reason, absent.detail.as_str()), (Some(Reason::NotInstalled), "z is not installed in node_modules"));
        fs::remove_dir_all(&root).expect("cleanup");
    }
}
