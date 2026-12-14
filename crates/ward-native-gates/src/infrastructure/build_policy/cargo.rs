//! Reads `Cargo.toml`: the dependency tables, the workspace ones and the target ones, each
//! dependency with the line of its key.

use super::cargo_package::{self as package, is_registry_wildcard};
use super::paths;
use super::tomltree::{field, keys, lookup};
use crate::domain::build_policy::{BuildEcosystem, BuildFileError, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag};
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

const FILE: &str = "Cargo.toml";
const LOCKFILE: &str = "Cargo.lock";
const TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub struct CargoBuildReader;

fn parse(root: &Path, dir: &str) -> Result<Option<(String, String)>, BuildFileError> {
    let file = paths::file(root, dir, FILE);
    if !file.is_file() {
        return Ok(None);
    }
    let shown = paths::relative(dir, FILE);
    log::debug!("event=build-policy-read-cargo file={shown}");
    let text = paths::read(&file, &shown)?;
    DeTable::parse(&text).map_err(|error| BuildFileError::new(&shown, &format!("not valid TOML: {}", error.message())))?;
    Ok(Some((shown, text)))
}

/// A table that holds dependency tables: the root, `workspace`, or one `target`.
struct Holder {
    path: Vec<String>,
    label: String,
}

fn holders(root: &DeTable<'_>) -> Vec<Holder> {
    let mut found = vec![Holder { path: Vec::new(), label: String::new() }, Holder { path: vec!["workspace".to_owned()], label: "workspace.".to_owned() }];
    if let Some(DeValue::Table(targets)) = lookup(root, &["target"]).map(Spanned::get_ref) {
        found.extend(keys(targets).into_iter().map(|target| Holder { path: vec!["target".to_owned(), target.to_owned()], label: format!("target.\"{target}\".") }));
    }
    found
}

fn version(value: &DeValue<'_>) -> Option<String> {
    match value {
        DeValue::String(text) => Some(text.as_ref().to_owned()),
        DeValue::Table(details) => match field(details, "version").map(Spanned::get_ref) {
            Some(DeValue::String(text)) => Some(text.as_ref().to_owned()),
            _ => None,
        },
        _ => None,
    }
}

/// A renamed dependency is the crate its `package` key names.
fn crate_of(key: &str, value: &DeValue<'_>) -> String {
    let renamed = match value {
        DeValue::Table(details) => match field(details, "package").map(Spanned::get_ref) {
            Some(DeValue::String(text)) => Some(text.as_ref().to_owned()),
            _ => None,
        },
        _ => None,
    };
    renamed.unwrap_or_else(|| key.to_owned())
}

impl BuildModelReader for CargoBuildReader {
    fn modules(&self, root: &Path, dir: &str) -> Result<Vec<String>, BuildFileError> {
        let Some((_, text)) = parse(root, dir)? else { return Ok(Vec::new()) };
        let Ok(document) = DeTable::parse(&text) else { return Ok(Vec::new()) };
        let Some(DeValue::Array(members)) = lookup(document.get_ref(), &["workspace", "members"]).map(Spanned::get_ref) else { return Ok(Vec::new()) };
        let patterns: Vec<String> = members.iter().filter_map(|item| if let DeValue::String(text) = item.get_ref() { Some(text.as_ref().to_owned()) } else { None }).collect();
        Ok(paths::workspace_members(root, dir, &patterns, FILE))
    }

    fn read(&self, root: &Path, dir: &str) -> Result<BuildModel, BuildFileError> {
        let Some((shown, text)) = parse(root, dir)? else { return Ok(BuildModel::default()) };
        let Ok(document) = DeTable::parse(&text) else { return Ok(BuildModel::default()) };
        let flag = if paths::file(root, dir, LOCKFILE).is_file() { Flag::Locked } else { Flag::None };
        let mut declarations = Vec::new();
        let mut wildcards = Vec::new();
        for holder in holders(document.get_ref()) {
            for table in TABLES {
                let path: Vec<&str> = holder.path.iter().map(String::as_str).chain(std::iter::once(table)).collect();
                let Some(DeValue::Table(entries)) = lookup(document.get_ref(), &path).map(Spanned::get_ref) else { continue };
                for (key, value) in entries.iter() {
                    let name = key.get_ref().as_ref();
                    if is_registry_wildcard(value.get_ref()) {
                        wildcards.push(package::located(name, "", &shown, paths::line_at(&text, key.span().start)));
                    }
                    if let Some(found) = version(value.get_ref()) {
                        declarations.push(Declaration {
                            ecosystem: BuildEcosystem::Cargo,
                            kind: DeclarationKind::Dependency,
                            name: name.to_owned(),
                            version: Some(found),
                            section: format!("{}{table}", holder.label),
                            identity: crate_of(name, value.get_ref()),
                            file: shown.clone(),
                            line: paths::line_at(&text, key.span().start),
                            flag,
                        });
                    }
                }
            }
        }
        let crates = package::package(root, dir, document.get_ref(), &text, &shown).into_iter().collect();
        let features = package::features(document.get_ref(), &text, &shown);
        Ok(BuildModel { declarations, crates, features, wildcards, locked: package::locked(root, dir)?, ..BuildModel::default() })
    }
}
