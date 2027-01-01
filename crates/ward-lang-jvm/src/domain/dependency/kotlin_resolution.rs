//! The edges of one Kotlin file: each import, read name and member call linked to the files that
//! declare it, through aliases, single imports, the file's own package and star imports.
use super::index::JvmSourceIndex;
use super::names::{qualify, simple_name, value_of};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary};

/// The edges from `summary` to the other files of `index`.
pub(super) fn edges(index: &JvmSourceIndex, summary: &FileSummary) -> Vec<DependencyEdge> {
    let resolution = Resolution::new(index, summary);
    let mut edges = Vec::new();
    // a file names the same type many times, and its specifier resolves the same each time
    let mut resolved: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for reference in &summary.imports {
        let specifier = reference.specifier.as_str();
        let targets = resolved.entry(specifier).or_insert_with(|| resolution.targets(specifier));
        for target in targets.iter().filter(|target| **target != summary.path) {
            edges.push(DependencyEdge { from: summary.path.clone(), to: target.clone(), reference: reference.clone() });
        }
    }
    edges
}

struct Resolution<'a> {
    index: &'a JvmSourceIndex,
    from: &'a str,
    declared: BTreeSet<&'a str>,
    package: String,
    stars: Vec<String>,
    aliases: BTreeMap<String, String>,
    singles: BTreeMap<String, String>,
}

impl<'a> Resolution<'a> {
    fn new(index: &'a JvmSourceIndex, summary: &'a FileSummary) -> Self {
        let mut resolution = Self {
            index,
            from: &summary.path,
            declared: summary.declared.iter().map(|symbol| symbol.name.as_str()).collect(),
            package: String::new(),
            stars: Vec::new(),
            aliases: BTreeMap::new(),
            singles: BTreeMap::new(),
        };
        let mut aliased = BTreeSet::new();
        for reference in &summary.imports {
            let value = value_of(&reference.specifier);
            if reference.specifier.starts_with("package:") {
                value.clone_into(&mut resolution.package);
            } else if reference.specifier.starts_with("alias:") {
                if let Some((alias, target)) = value.split_once('=') {
                    resolution.aliases.insert(alias.to_owned(), target.to_owned());
                    aliased.insert(target);
                }
            } else if reference.specifier.starts_with("on-demand:") {
                resolution.stars.push(value.to_owned());
            }
        }
        for reference in &summary.imports {
            let value = value_of(&reference.specifier);
            if reference.specifier.starts_with("import:") && !aliased.contains(value) {
                resolution.singles.insert(simple_name(value).to_owned(), value.to_owned());
            }
        }
        resolution
    }

    fn targets(&self, specifier: &str) -> BTreeSet<String> {
        let value = value_of(specifier);
        match specifier.split_once(':').map(|(kind, _)| kind) {
            Some("import") => self.visible(value),
            Some("name" | "fqn") => self.name(value),
            Some("wild") => self.name(value.split_once('=').map_or(value, |(_, name)| name)),
            Some("member") => self.member(value),
            _ => BTreeSet::new(),
        }
    }

    fn name(&self, value: &str) -> BTreeSet<String> {
        let segments: Vec<&str> = value.split('.').collect();
        for count in (2..=segments.len()).rev() {
            let files = self.visible(&segments[..count].join("."));
            if !files.is_empty() {
                return files;
            }
        }
        self.simple(segments[0])
    }

    fn simple(&self, name: &str) -> BTreeSet<String> {
        if let Some(target) = self.aliases.get(name) {
            return self.visible(target);
        }
        if let Some(target) = self.singles.get(name) {
            return self.visible(target);
        }
        let own = qualify(&self.package, name);
        if self.declared.contains(own.as_str()) {
            return BTreeSet::new();
        }
        let same_package = self.visible(&own);
        if !same_package.is_empty() {
            return same_package;
        }
        self.stars.iter().flat_map(|imported| self.visible(&qualify(imported, name))).collect()
    }

    fn member(&self, name: &str) -> BTreeSet<String> {
        let own = qualify(&self.package, name);
        if !name.chars().next().is_some_and(char::is_lowercase) || self.declared.contains(own.as_str()) {
            return BTreeSet::new();
        }
        let mut files = self.visible(&own);
        files.extend(self.stars.iter().flat_map(|imported| self.visible(&qualify(imported, name))));
        files
    }

    fn visible(&self, type_name: &str) -> BTreeSet<String> {
        self.index.visible_declarations(self.from, type_name).into_iter().collect()
    }
}
