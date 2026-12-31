//! The references of one Java file resolved into edges. A simple type name is looked up in the
//! order of JLS 6.4.1: a single-type import, a type declared in the file, a type of the same
//! package, then the on-demand imports, of which every match counts.

use super::index::JvmSourceIndex;
use super::names::{qualify, simple_name, value_of};
use std::collections::{BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary};

struct Resolution<'a> {
    index: &'a JvmSourceIndex,
    summary: &'a FileSummary,
    package: String,
    single: HashMap<String, String>,
    on_demand: Vec<String>,
    declared: HashSet<String>,
}

/// The edges from `summary`, one per reference that resolves to another file.
pub(super) fn edges(index: &JvmSourceIndex, summary: &FileSummary) -> Vec<DependencyEdge> {
    let mut resolution = Resolution {
        index,
        summary,
        package: String::new(),
        single: HashMap::new(),
        on_demand: Vec::new(),
        declared: summary
            .declared
            .iter()
            .map(|symbol| simple_name(&symbol.name).to_owned())
            .collect(),
    };
    resolution.read_imports();
    let mut found = Vec::new();
    // a file names the same type many times, and its specifier resolves the same each time
    let mut resolved: HashMap<&str, BTreeSet<String>> = HashMap::new();
    for reference in &summary.imports {
        let specifier = reference.specifier.as_str();
        let targets = resolved.entry(specifier).or_insert_with(|| resolution.targets(specifier));
        for target in targets.iter().filter(|target| **target != summary.path) {
            found.push(DependencyEdge {
                from: summary.path.clone(),
                to: target.clone(),
                reference: reference.clone(),
            });
        }
    }
    found
}

fn prefix(segments: &[&str], count: usize) -> String {
    segments[..count].join(".")
}

impl Resolution<'_> {
    fn read_imports(&mut self) {
        for reference in &self.summary.imports {
            let specifier = reference.specifier.as_str();
            let value = value_of(specifier);
            if specifier.starts_with("package:") {
                value.clone_into(&mut self.package);
            } else if specifier.starts_with("import:") {
                self.single
                    .insert(simple_name(value).to_owned(), value.to_owned());
            } else if specifier.starts_with("on-demand:") {
                self.on_demand.push(value.to_owned());
            }
        }
    }

    fn targets(&self, specifier: &str) -> BTreeSet<String> {
        let value = value_of(specifier);
        if specifier.starts_with("import:") {
            self.visible(value)
        } else if specifier.starts_with("static:") {
            self.static_member(value)
        } else if specifier.starts_with("name:") || specifier.starts_with("fqn:") {
            self.name(value)
        } else if specifier.starts_with("wild:") {
            self.name(value.split_once('=').map_or(value, |(_, name)| name))
        } else {
            BTreeSet::new()
        }
    }

    /// A static import names a member or a type; the longest declared prefix is the type.
    fn static_member(&self, value: &str) -> BTreeSet<String> {
        let segments: Vec<&str> = value.split('.').collect();
        (1..=segments.len())
            .rev()
            .map(|count| self.visible(&prefix(&segments, count)))
            .find(|files| !files.is_empty())
            .unwrap_or_default()
    }

    /// A qualified name resolves by its longest declared prefix, else by its first segment.
    fn name(&self, value: &str) -> BTreeSet<String> {
        let segments: Vec<&str> = value.split('.').collect();
        (2..=segments.len())
            .rev()
            .map(|count| self.visible(&prefix(&segments, count)))
            .find(|files| !files.is_empty())
            .unwrap_or_else(|| self.simple(segments[0]))
    }

    fn simple(&self, name: &str) -> BTreeSet<String> {
        if let Some(imported) = self.single.get(name) {
            return self.visible(imported);
        }
        if self.declared.contains(name) {
            return BTreeSet::new();
        }
        let same_package = self.visible(&qualify(&self.package, name));
        if !same_package.is_empty() {
            return same_package;
        }
        self.on_demand
            .iter()
            .flat_map(|imported| self.visible(&qualify(imported, name)))
            .collect()
    }

    fn visible(&self, type_name: &str) -> BTreeSet<String> {
        self.index
            .visible_declarations(&self.summary.path, type_name)
            .into_iter()
            .collect()
    }
}
