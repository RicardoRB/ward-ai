//! The package facts of `Cargo.toml` and `Cargo.lock` that the Cargo-only rules read: the common metadata of a
//! crate, its feature names, its wildcard dependencies and the crates the lockfile holds.

use super::paths;
use super::tomltree::{field, lookup, string};
use crate::domain::build_policy::model::{CrateMetadata, Located};
use crate::domain::build_policy::BuildFileError;
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

const METADATA: [&str; 6] = ["description", "license", "license-file", "repository", "keywords", "categories"];
const LOCKFILE: &str = "Cargo.lock";
/// Stands for `publish = false` (or an empty list) of `[workspace.package]` in the set of inherited fields.
const CLOSED: &str = "!publish";

fn is_set(value: &DeValue<'_>) -> bool {
    match value {
        DeValue::String(text) => !text.is_empty(),
        DeValue::Array(items) => items.iter().any(|item| matches!(item.get_ref(), DeValue::String(text) if !text.is_empty())),
        _ => false,
    }
}

fn is_closed(value: &DeValue<'_>) -> bool {
    match value {
        DeValue::Boolean(open) => !open,
        DeValue::Array(registries) => registries.is_empty(),
        _ => false,
    }
}

/// The fields `[workspace.package]` of a manifest sets, so that `field.workspace = true` can be resolved.
fn workspace_fields(document: &DeTable<'_>) -> Vec<String> {
    let Some(DeValue::Table(package)) = lookup(document, &["workspace", "package"]).map(Spanned::get_ref) else { return Vec::new() };
    let mut fields: Vec<String> = METADATA.iter().filter(|key| field(package, key).is_some_and(|value| is_set(value.get_ref()))).map(|key| (*key).to_owned()).collect();
    if field(package, "publish").is_some_and(|value| is_closed(value.get_ref())) {
        fields.push(CLOSED.to_owned());
    }
    fields
}

fn inherits(value: &DeValue<'_>) -> bool {
    matches!(value, DeValue::Table(table) if field(table, "workspace").is_some_and(|flag| matches!(flag.get_ref(), DeValue::Boolean(true))))
}

fn inherited(root: &Path, dir: &str, own: &DeTable<'_>) -> Vec<String> {
    let here = workspace_fields(own);
    if !dir.is_empty() && here.is_empty() {
        let manifest = paths::file(root, "", "Cargo.toml");
        let Ok(text) = std::fs::read_to_string(manifest) else { return Vec::new() };
        return DeTable::parse(&text).map(|document| workspace_fields(document.get_ref())).unwrap_or_default();
    }
    here
}

/// The `[package]` of a manifest, or nothing for a virtual workspace.
pub fn package(root: &Path, dir: &str, own: &DeTable<'_>, text: &str, shown: &str) -> Option<CrateMetadata> {
    let Some(DeValue::Table(table)) = lookup(own, &["package"]).map(Spanned::get_ref) else { return None };
    let line = lookup(own, &["package"]).map_or(0, |value| paths::line_at(text, value.span().start));
    let workspace = inherited(root, dir, own);
    let set = |key: &str| field(table, key).is_some_and(|value| is_set(value.get_ref()) || (inherits(value.get_ref()) && workspace.iter().any(|name| name == key)));
    let present = METADATA.iter().filter(|key| set(key)).map(|key| (*key).to_owned()).collect();
    let closed = field(table, "publish").is_some_and(|value| is_closed(value.get_ref()) || (inherits(value.get_ref()) && workspace.iter().any(|name| name == CLOSED)));
    let name = string(table, &["name"]).unwrap_or_default().to_owned();
    Some(CrateMetadata { name, publishable: !closed, present, file: shown.to_owned(), line })
}

/// The names of `[features]` with the line of each key.
pub fn features(own: &DeTable<'_>, text: &str, shown: &str) -> Vec<Located> {
    let Some(DeValue::Table(table)) = lookup(own, &["features"]).map(Spanned::get_ref) else { return Vec::new() };
    table.iter().map(|(key, _)| located(key.get_ref().as_ref(), "", shown, paths::line_at(text, key.span().start))).collect()
}

pub fn located(name: &str, detail: &str, file: &str, line: usize) -> Located {
    Located { name: name.to_owned(), detail: detail.to_owned(), file: file.to_owned(), line }
}

/// Whether a dependency asks for any version of a crate from a registry (a `git` or `path` source is not one).
pub fn is_registry_wildcard(value: &DeValue<'_>) -> bool {
    match value {
        DeValue::String(text) => text.trim() == "*",
        DeValue::Table(details) => {
            let version = string(details, &["version"]).is_some_and(|text| text.trim() == "*");
            version && field(details, "git").is_none() && field(details, "path").is_none()
        }
        _ => false,
    }
}

/// The `[[package]]` entries of `Cargo.lock` next to the manifest, each with the line of its table.
pub fn locked(root: &Path, dir: &str) -> Result<Vec<Located>, BuildFileError> {
    let file = paths::file(root, dir, LOCKFILE);
    if !file.is_file() {
        return Ok(Vec::new());
    }
    let shown = paths::relative(dir, LOCKFILE);
    let text = paths::read(&file, &shown)?;
    let document = DeTable::parse(&text).map_err(|error| BuildFileError::new(&shown, &format!("not valid TOML: {}", error.message())))?;
    let Some(DeValue::Array(entries)) = lookup(document.get_ref(), &["package"]).map(Spanned::get_ref) else { return Ok(Vec::new()) };
    let found = entries.iter().filter_map(|entry| {
        let DeValue::Table(table) = entry.get_ref() else { return None };
        Some(located(string(table, &["name"])?, string(table, &["version"])?, &shown, paths::line_at(&text, entry.span().start)))
    });
    Ok(found.collect())
}
