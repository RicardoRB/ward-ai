//! Checks the pnpm catalogs of `pnpm-workspace.yaml` against the `catalog:` references of the
//! package manifests. In the unused mode it reports a catalog entry that no manifest references; in
//! the references mode it reports a `catalog:` reference to an entry the catalogs do not define,
//! which pnpm would reject. `catalog:` with no name refers to the default catalog.

use super::facts::FileFacts;
use super::over_facts::{FactsCheck, OverFacts};
use super::reported_at;
use crate::domain::project::catalogs::{CatalogEntry, DEFAULT, REFERENCE, override_references, parse, reference};
use crate::domain::project::manifest::{Member, Value};
use crate::domain::project::manifests::{Manifest, SECTIONS, by_directory};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const WORKSPACE: &str = "pnpm-workspace.yaml";
/// Where a manifest overrides versions; pnpm reads its own under `pnpm`.
const OVERRIDES: [&str; 2] = ["overrides", "resolutions"];
const PNPM: &str = "pnpm";

/// The check of unused catalog entries, or of undefined catalog references; `{value}` of the
/// message is the dependency name.
#[derive(Debug, Clone)]
pub struct CatalogCheck {
    message: String,
    references: bool,
}

impl CatalogCheck {
    /// The check with its message; `references` reports undefined references instead of unused
    /// entries.
    #[must_use]
    pub const fn new(message: String, references: bool) -> OverFacts<Self> {
        OverFacts(Self {
            message,
            references,
        })
    }

    /// The catalog references of one manifest; each is recorded as referenced.
    fn references_of(
        &self,
        owner: &Manifest,
        catalogs: &[CatalogEntry],
        referenced: &mut BTreeSet<(String, String)>,
    ) -> Vec<ProjectMatch> {
        let mut found = Vec::new();
        for dependency in SECTIONS.iter().flat_map(|s| owner.manifest.entries(s)) {
            let Value::Text(text) = &dependency.value else {
                continue;
            };
            let Some(name) = text.strip_prefix(REFERENCE) else {
                continue;
            };
            let catalog = if name.is_empty() { DEFAULT } else { name };
            referenced.insert((catalog.to_owned(), dependency.key.clone()));
            if self.references && !defines(catalogs, catalog, &dependency.key) {
                let (line, column) = (dependency.line, dependency.column);
                found.push(reported_at(
                    &owner.path,
                    line,
                    column,
                    &self.message,
                    &dependency.key,
                ));
            }
        }
        found
    }

    /// The catalog entries that no manifest references.
    fn unused_entries(
        &self,
        catalogs: &[CatalogEntry],
        referenced: &BTreeSet<(String, String)>,
    ) -> Vec<ProjectMatch> {
        catalogs
            .iter()
            .filter(|entry| {
                !referenced.contains(&(entry.catalog.clone(), entry.dependency.clone()))
            })
            .map(|e| reported_at(WORKSPACE, e.line, e.column, &self.message, &e.dependency))
            .collect()
    }
}

/// The catalog entries that the version overrides of one manifest name.
fn overridden(owner: &Manifest) -> Vec<(String, String)> {
    let own = OVERRIDES.iter().flat_map(|key| owner.manifest.entries(key));
    let pnpm = owner.manifest.entries(PNPM).iter().filter(|member| OVERRIDES.contains(&member.key.as_str())).flat_map(|member| members(&member.value));
    own.chain(pnpm).filter_map(|member| match &member.value {
        Value::Text(version) => reference(&member.key, version),
        _ => None,
    })
    .collect()
}

fn members(value: &Value) -> &[Member] {
    match value {
        Value::Object(members) => members,
        _ => &[],
    }
}

impl FactsCheck for CatalogCheck {
    fn join_facts(&self, _facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let Some(workspace) = files.text(WORKSPACE) else {
            return Vec::new();
        };
        let catalogs = parse(workspace);
        let mut referenced: BTreeSet<(String, String)> = override_references(workspace).into_iter().collect();
        let mut found = Vec::new();
        for owner in by_directory(files).values() {
            found.extend(self.references_of(owner, &catalogs, &mut referenced));
            referenced.extend(overridden(owner));
        }
        if !self.references {
            found.extend(self.unused_entries(&catalogs, &referenced));
        }
        found
    }
}

fn defines(catalogs: &[CatalogEntry], catalog: &str, dependency: &str) -> bool {
    catalogs
        .iter()
        .any(|entry| entry.catalog == catalog && entry.dependency == dependency)
}
