//! The packages a `Cargo.toml` declares and the scope each one has.

use super::lock::normalize;
use crate::domain::dependency::{DependencyScope, InventoryError};
use crate::infrastructure::dependency::globs::{directories, matches_any};
use std::path::{Path, PathBuf};
use toml::{Table, Value};

pub const MANIFEST: &str = "Cargo.toml";
const TABLES: [(&str, DependencyScope); 3] = [("dependencies", DependencyScope::Runtime), ("build-dependencies", DependencyScope::Development), ("dev-dependencies", DependencyScope::Test)];

#[derive(Debug, Clone)]
pub struct CargoManifest {
    /// The member directory relative to the project root, `""` for the root.
    pub path: String,
    pub manifest: String,
    /// Normalized crate name and widest scope, in declaration order.
    pub declared: Vec<(String, DependencyScope)>,
}

impl CargoManifest {
    pub fn read(root: &Path, dir: &Path) -> Result<CargoManifest, InventoryError> {
        let path = dir.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let manifest = if path.is_empty() { MANIFEST.to_owned() } else { format!("{path}/{MANIFEST}") };
        let file = dir.join(MANIFEST);
        if !file.is_file() {
            return Ok(CargoManifest { path, manifest, declared: Vec::new() });
        }
        let project = root.to_string_lossy();
        let text = std::fs::read_to_string(&file).map_err(|_| InventoryError::new(&project, &manifest, "it cannot be read", "check its permissions"))?;
        let parsed: Table = text.parse().map_err(|_| InventoryError::new(&project, &manifest, "it is not valid TOML", "fix the TOML syntax"))?;
        let mut declared = Vec::new();
        collect(&parsed, &mut declared);
        for target in parsed.get("target").and_then(Value::as_table).into_iter().flat_map(Table::values).filter_map(Value::as_table) {
            collect(target, &mut declared);
        }
        Ok(CargoManifest { path, manifest, declared })
    }
}

fn collect(table: &Table, declared: &mut Vec<(String, DependencyScope)>) {
    for (name, scope) in TABLES {
        let Some(Value::Table(dependencies)) = table.get(name) else { continue };
        for (key, value) in dependencies {
            let renamed = value.as_table().and_then(|body| body.get("package")).and_then(Value::as_str).unwrap_or(key);
            let crate_name = normalize(renamed);
            match declared.iter_mut().find(|(own, _)| *own == crate_name) {
                Some((_, own)) => *own = DependencyScope::widest(*own, scope),
                None => declared.push((crate_name, scope)),
            }
        }
    }
}

/// The member directories of the workspace the root manifest declares, sorted by path.
pub fn members(root: &Path) -> Vec<PathBuf> {
    let manifest = parsed(root);
    if !manifest.contains_key("workspace") {
        return Vec::new();
    }
    let include = globs(&manifest, "members");
    let exclude = globs(&manifest, "exclude");
    let mut found: Vec<PathBuf> = directories(root).into_iter().filter(|dir| dir.join(MANIFEST).is_file() && matches_any(&include, root, dir) && !matches_any(&exclude, root, dir)).collect();
    found.sort_by_key(|dir| dir.to_string_lossy().into_owned());
    found
}

fn parsed(root: &Path) -> Table {
    std::fs::read_to_string(root.join(MANIFEST)).ok().and_then(|text| text.parse().ok()).unwrap_or_default()
}

fn globs(manifest: &Table, key: &str) -> Vec<String> {
    let workspace = manifest.get("workspace").and_then(Value::as_table);
    workspace.and_then(|table| table.get(key)).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root(files: &[(&str, &str)]) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-cargo-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        root
    }

    #[test]
    fn tables_targets_and_renames_give_the_declared_crates() {
        let text = "[dependencies]\nSerde_Json = \"1\"\nalias = { package = \"real_name\", version = \"1\" }\n[dev-dependencies]\nserde-json = \"1\"\ntempfile = \"3\"\n[build-dependencies]\ncc = \"1\"\n[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n";
        let dir = root(&[("Cargo.toml", text)]);
        let manifest = CargoManifest::read(&dir, &dir).unwrap();
        let _ = fs::remove_dir_all(&dir);
        let declared: Vec<String> = manifest.declared.iter().map(|(name, scope)| format!("{name}:{}", scope.name())).collect();
        assert_eq!(declared, ["serde-json:runtime", "real-name:runtime", "cc:development", "tempfile:test", "libc:runtime"]);
    }

    #[test]
    fn a_missing_or_broken_manifest_is_empty_or_an_error() {
        let dir = root(&[("Cargo.toml", "[")]);
        let error = CargoManifest::read(&dir, &dir).unwrap_err();
        assert_eq!((error.subject.as_str(), error.reason.as_str()), ("Cargo.toml", "it is not valid TOML"));
        let member = CargoManifest::read(&dir, &dir.join("sub")).unwrap();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!((member.manifest.as_str(), member.declared.len()), ("sub/Cargo.toml", 0));
    }

    #[test]
    fn workspace_members_are_the_folders_the_globs_select() {
        let text = "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"crates/old\"]\n";
        let dir = root(&[("Cargo.toml", text), ("crates/a/Cargo.toml", ""), ("crates/old/Cargo.toml", ""), ("crates/none/readme", "")]);
        let found: Vec<String> = members(&dir).iter().map(|member| member.strip_prefix(&dir).unwrap().to_string_lossy().into_owned()).collect();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(found, ["crates/a"]);
        let plain = root(&[("Cargo.toml", "[package]\nname = \"x\"\n"), ("crates/a/Cargo.toml", "")]);
        assert!(members(&plain).is_empty());
        let _ = fs::remove_dir_all(&plain);
    }
}
