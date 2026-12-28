//! Resolves Rust module paths to files. `crate::a::b` names module `b` of module `a` of the
//! importing crate, `self` and `super` start from the module of the importing file, and the name of
//! a workspace crate starts at that crate's root. A path whose last segments name items resolves to
//! the deepest module a file defines, so `use crate::a::Thing` is an edge to the file of `a`. A path
//! into a crate outside the project produces no edge.

mod imports;

use std::collections::HashMap;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer};

const SEPARATOR: &str = "::";
const CRATE: &str = "crate";
const SELF: &str = "self";
const SUPER: &str = "super";

/// One crate of a Cargo project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustCrate {
    /// The name other crates use in a path: the package name with `-` as `_`.
    pub name: String,
    /// The project-root-relative directory that holds `lib.rs` or `main.rs`, with `/` separators.
    pub source_directory: String,
}

/// A module of a crate, named by the path from the crate root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustModule {
    /// The name of the crate.
    pub krate: String,
    /// The module names below the crate root; empty for the root itself.
    pub segments: Vec<String>,
}

impl RustModule {
    /// The key of the module: the crate name, then each segment, joined by `::`.
    #[must_use]
    pub fn name(&self) -> String {
        std::iter::once(self.krate.as_str())
            .chain(self.segments.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(SEPARATOR)
    }

    fn root(krate: &str) -> Self {
        Self { krate: krate.to_owned(), segments: Vec::new() }
    }

    fn parent(&self) -> Option<Self> {
        let (_, kept) = self.segments.split_last()?;
        Some(Self { krate: self.krate.clone(), segments: kept.to_vec() })
    }

    fn child(&self, names: &[String]) -> Self {
        Self { krate: self.krate.clone(), segments: [self.segments.as_slice(), names].concat() }
    }
}

/// The crates of a Cargo project, which map a source file to its module and a crate name to its
/// root. A file that is not a module of a library or binary root, such as an example or a test,
/// has no module.
#[derive(Debug, Clone, Default)]
pub struct RustProjectLayout {
    crates: Vec<RustCrate>,
}

impl RustProjectLayout {
    /// The layout of `crates`.
    #[must_use]
    pub const fn new(crates: Vec<RustCrate>) -> Self {
        Self { crates }
    }

    fn krate(&self, name: &str) -> Option<&RustCrate> {
        self.crates.iter().find(|krate| krate.name == name)
    }

    /// The module the file at `path` defines, if it defines one.
    #[must_use]
    pub fn module_of(&self, path: &str) -> Option<RustModule> {
        // The first crate of the longest directory, as `Stream.max` picks it in 0.12.x.
        let owner = self
            .crates
            .iter()
            .filter(|krate| path.starts_with(&prefix(krate)))
            .rev()
            .max_by_key(|krate| krate.source_directory.len())?;
        module_in(owner, &path[prefix(owner).len()..])
    }
}

fn prefix(krate: &RustCrate) -> String {
    if krate.source_directory.is_empty() {
        String::new()
    } else {
        format!("{}/", krate.source_directory)
    }
}

pub(crate) fn module_in(krate: &RustCrate, relative: &str) -> Option<RustModule> {
    let parts: Vec<&str> = relative.strip_suffix(".rs")?.split('/').collect();
    if parts[0] == "bin" && parts.len() > 1 {
        return None;
    }
    let root_file = parts.len() == 1 && ["lib", "main"].contains(&parts[0]);
    let keep = if root_file || parts.last() == Some(&"mod") { parts.len() - 1 } else { parts.len() };
    let segments = parts[..keep].iter().map(|part| (*part).to_owned()).collect();
    Some(RustModule { krate: krate.name.clone(), segments })
}

/// Links Rust files through the modules their `use` paths and `mod x;` declarations name.
#[derive(Debug, Clone)]
pub struct RustDependencyResolver {
    layout: RustProjectLayout,
}

impl RustDependencyResolver {
    /// The resolver for the crates of `layout`.
    #[must_use]
    pub const fn new(layout: RustProjectLayout) -> Self {
        Self { layout }
    }

    fn target(&self, specifier: &str, owner: Option<&RustModule>, files: &HashMap<String, String>) -> Option<String> {
        let segments: Vec<String> = specifier.split(SEPARATOR).map(str::to_owned).collect();
        let first = segments[0].as_str();
        let start = match first {
            CRATE => owner.map(|module| RustModule::root(&module.krate)),
            SELF => owner.cloned(),
            SUPER => segments
                .iter()
                .take_while(|segment| *segment == SUPER)
                .try_fold(owner.cloned()?, |module, _| module.parent()),
            _ => self.layout.krate(first).map(|krate| RustModule::root(&krate.name)),
        }?;
        let skip = if first == SUPER { segments.iter().take_while(|s| *s == SUPER).count() } else { 1 };
        let rest = &segments[skip..];
        (0..=rest.len()).rev().find_map(|length| files.get(&start.child(&rest[..length]).name()).cloned())
    }
}

impl DependencyResolver for RustDependencyResolver {
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        let mut files: HashMap<String, String> = HashMap::new();
        for summary in summaries {
            if let Some(module) = self.layout.module_of(&summary.path) {
                // Two files that claim one module, such as alternatives under `cfg`: the smaller path.
                files
                    .entry(module.name())
                    .and_modify(|known| {
                        if summary.path < *known {
                            known.clone_from(&summary.path);
                        }
                    })
                    .or_insert_with(|| summary.path.clone());
            }
        }
        let mut edges = Vec::new();
        for summary in summaries {
            let owner = self.layout.module_of(&summary.path);
            for reference in &summary.imports {
                if let Some(to) = self.target(&reference.specifier, owner.as_ref(), &files)
                    && to != summary.path
                {
                    edges.push(DependencyEdge { from: summary.path.clone(), to, reference: reference.clone() });
                }
            }
        }
        edges
    }
}

/// Summarizes a Rust file by the modules it names: each `use` path and each `mod x;` becomes a
/// reference spelled as a path from `crate`, `self`, `super` or another crate. A path inside an
/// inline module is rewritten against the file's module, so that `use super::*` in a `tests`
/// module is a reference to the file itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustFileSummarizer;

impl FileSummarizer for RustFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        FileSummary::declarations(unit.path(), Vec::new(), imports::references(tree), Vec::new())
    }
}
