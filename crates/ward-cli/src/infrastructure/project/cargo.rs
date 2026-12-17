//! A Cargo project and the members of its workspace, read from `Cargo.toml`; cargo never runs.

use super::globs;
use crate::domain::project::{BuildTool, Framework, Language, Project};
use std::fs;
use std::path::Path;

pub const MANIFEST: &str = "Cargo.toml";

pub fn project_at(dir: &Path) -> Project {
    Project::new(dir.to_path_buf(), Language::Rust, BuildTool::Cargo, Framework::None)
}

/// The manifest, leniently: a missing, unreadable or malformed file is an empty table.
fn manifest(dir: &Path) -> toml::Table {
    fs::read_to_string(dir.join(MANIFEST)).ok().and_then(|text| text.parse().ok()).unwrap_or_default()
}

/// The `package.name` of the manifest in `dir`, if it names a package.
pub fn package_name(dir: &Path) -> Option<String> {
    manifest(dir).get("package")?.get("name")?.as_str().filter(|name| !name.trim().is_empty()).map(str::to_owned)
}

fn globs_of(manifest: &toml::Table, key: &str) -> Vec<String> {
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get(key))
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Whether `candidate` has a manifest, is listed in `workspace.members` of `root` and is not in
/// `workspace.exclude`.
pub fn is_member(root: &Path, candidate: &Path) -> bool {
    if !candidate.join(MANIFEST).is_file() {
        return false;
    }
    let manifest = manifest(root);
    globs::matches_any(&globs_of(&manifest, "members"), root, candidate) && !globs::matches_any(&globs_of(&manifest, "exclude"), root, candidate)
}

/// The directories whose crates the build declares: the root package, then each workspace member.
pub fn declared_members(root: &Path) -> Vec<std::path::PathBuf> {
    let package = package_name(root).map(|_| root.to_path_buf());
    package.into_iter().chain(members(root)).collect()
}

/// The member directories of the workspace at `root`, sorted and without `root`; empty when it is
/// not a workspace root.
pub fn members(root: &Path) -> Vec<std::path::PathBuf> {
    if !manifest(root).contains_key("workspace") {
        return Vec::new();
    }
    let mut members: Vec<std::path::PathBuf> = super::walk::directories_below(root, super::walk::MAX_SEARCH_DEPTH).into_iter().filter(|dir| dir != root && is_member(root, dir)).collect();
    members.sort();
    members
}
