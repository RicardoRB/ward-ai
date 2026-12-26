//! A crate's license from the `license` field (an SPDX expression) of its own `Cargo.toml`: the copy
//! cargo unpacked in `<cargo home>/registry/src/<index>/<name>-<version>`, or a vendored copy in
//! `vendor/<name>` under the member directory or the project root. A legacy `MIT/Apache-2.0` reads
//! as `MIT OR Apache-2.0`. A crate that declares no `license` is reported as such, never guessed
//! from a `license-file`. Ward never runs cargo.

use crate::domain::dependency::Dependency;
use crate::domain::license::{DeclaredLicense, LicenseLookup, LicenseMetadata, Reason};
use crate::domain::project::Project;
use std::fs;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "Cargo.toml";

pub struct CargoLicenseMetadata {
    cargo_home: PathBuf,
}

impl CargoLicenseMetadata {
    /// `cargo_home` holds `registry/src`, usually `~/.cargo`.
    pub fn new(cargo_home: PathBuf) -> CargoLicenseMetadata {
        CargoLicenseMetadata { cargo_home }
    }

    fn candidates(&self, project: &Project, module_path: &str, name: &str, version: &str) -> Vec<PathBuf> {
        let mut manifests = vec![project.root.join(module_path).join("vendor").join(name).join(MANIFEST), project.root.join("vendor").join(name).join(MANIFEST)];
        let mut indexes: Vec<PathBuf> = fs::read_dir(self.cargo_home.join("registry/src")).map(|listed| listed.flatten().map(|entry| entry.path()).collect()).unwrap_or_default();
        indexes.sort();
        manifests.extend(indexes.into_iter().map(|index| index.join(format!("{name}-{version}")).join(MANIFEST)));
        let mut seen: Vec<PathBuf> = Vec::new();
        for manifest in manifests.into_iter().filter(|file| file.is_file()) {
            if !seen.contains(&manifest) {
                seen.push(manifest);
            }
        }
        seen
    }
}

impl LicenseMetadata for CargoLicenseMetadata {
    fn lookup(&self, project: &Project, module_path: &str, dependency: &Dependency) -> LicenseLookup {
        let (name, version) = (&dependency.id.name, &dependency.id.version);
        let mut other = false;
        for manifest in self.candidates(project, module_path, name, version) {
            let Some(package) = package(&manifest) else { continue };
            if package.get("version").and_then(toml::Value::as_str) == Some(version) {
                return declared(package.get("license").and_then(toml::Value::as_str));
            }
            other = true;
        }
        if other {
            return LicenseLookup::missing(Reason::VersionMismatch, &format!("the vendored version differs from {version}"));
        }
        LicenseLookup::missing(Reason::NotInstalled, &format!("{name} {version} is not in the cargo registry cache or vendor directory"))
    }
}

fn package(manifest: &Path) -> Option<toml::Table> {
    let table: toml::Table = fs::read_to_string(manifest).ok()?.parse().ok()?;
    table.get("package")?.as_table().cloned()
}

fn declared(license: Option<&str>) -> LicenseLookup {
    match license.filter(|text| !text.trim().is_empty()) {
        Some(text) => LicenseLookup::found(DeclaredLicense::of(&text.replace('/', " OR ")), "Cargo.toml"),
        None => LicenseLookup::missing(Reason::NoLicenseDeclared, "Cargo.toml declares no license"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem};
    use crate::domain::project::BuildTool;
    use crate::domain::test_support::dependency;

    fn manifest(root: &Path, dir: &str, text: &str) {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join(MANIFEST), text).unwrap();
    }

    #[test]
    fn reads_registry_and_vendored_manifests_and_names_what_is_missing() {
        let root = std::env::temp_dir().join(format!("ward-cargo-license-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        manifest(&root, "home/registry/src/idx/a-1.0.0", "[package]\nname=\"a\"\nversion=\"1.0.0\"\nlicense=\"MIT/Apache-2.0\"\n");
        manifest(&root, "app/vendor/b", "[package]\nname=\"b\"\nversion=\"2.0.0\"\n");
        let project = Project::new(root.join("app"), BuildTool::Cargo, false);
        let reader = CargoLicenseMetadata::new(root.join("home"));
        let look = |name: &str, version: &str| reader.lookup(&project, "", &dependency(Ecosystem::CratesIo, name, version, DependencyScope::Runtime, true));
        assert_eq!(look("a", "1.0.0").license.unwrap().describe(), "MIT OR Apache-2.0");
        assert_eq!(look("b", "2.0.0").reason, Some(Reason::NoLicenseDeclared));
        assert_eq!(look("b", "3.0.0").reason, Some(Reason::VersionMismatch));
        assert_eq!(look("c", "1.0.0").reason, Some(Reason::NotInstalled));
        fs::remove_dir_all(&root).expect("cleanup");
    }
}
