//! Whether the JSX of a file is compiled to direct creation of DOM elements, as Solid does, or to
//! elements of a virtual DOM, as React and Preact do. The first of these says which: the
//! `@jsxImportSource` comment of the file, its imports, the `jsxImportSource` of the nearest
//! folder up the path with a `tsconfig`, and the dependencies of the nearest `package.json` that
//! names either side. When none says so, or one names both, the JSX builds a virtual DOM.

use super::runtime::nearest;
use crate::domain::dependency::tsconfig_text;
use crate::domain::project::implicit::is_tsconfig;
use crate::domain::project::imports::imported_names;
use crate::domain::project::manifest::{NodeManifest, Value};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

const SOLID: &str = "solid-js";
/// The packages whose JSX builds a virtual DOM.
const VIRTUAL: [&str; 2] = ["react", "preact"];
const PRAGMA: &str = "@jsxImportSource";
const DEPENDENCY_SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "peerDependencies"];

/// What the project configs say, by project-relative folder (`""` is the root): `true` when the
/// JSX under it creates DOM elements.
#[derive(Clone, Debug, Default)]
pub struct JsxRuntimes {
    configs: BTreeMap<String, bool>,
    packages: BTreeMap<String, bool>,
}

impl JsxRuntimes {
    /// What the configs among `files` declare, by their project-relative paths.
    #[must_use]
    pub fn read(files: &BTreeMap<String, String>) -> Self {
        let mut runtimes = Self::default();
        for (path, text) in files {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            if name == "package.json" {
                declare(&mut runtimes.packages, folder, dependency_side(text));
            } else if is_tsconfig(name) {
                declare(&mut runtimes.configs, folder, config_side(text));
            }
        }
        runtimes
    }

    /// Whether the JSX of `unit`, whose tree is `tree`, creates DOM elements.
    #[must_use]
    pub fn creates_dom(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool {
        pragma(unit.text())
            .map(is_dom_source)
            .or_else(|| import_side(tree))
            .or_else(|| nearest(&self.configs, unit.path()).copied())
            .or_else(|| nearest(&self.packages, unit.path()).copied())
            .unwrap_or(false)
    }

    /// Text that changes when what a folder declares does; empty when no folder declares.
    #[must_use]
    pub fn digest(&self) -> String {
        [("config", &self.configs), ("package", &self.packages)]
            .iter()
            .flat_map(|(kind, folders)| folders.iter().map(move |(folder, dom)| format!("{kind}:{folder}={dom};")))
            .collect()
    }
}

/// Records what a config says for its folder; two that disagree leave the virtual DOM.
fn declare(folders: &mut BTreeMap<String, bool>, folder: &str, side: Option<bool>) {
    if let Some(dom) = side {
        *folders.entry(folder.to_owned()).or_insert(true) &= dom;
    }
}

/// The side the two flags name: none when neither is set, and the virtual DOM when both are.
fn side(dom: bool, virtual_dom: bool) -> Option<bool> {
    (dom || virtual_dom).then_some(dom && !virtual_dom)
}

/// Whether the JSX import source `source` is the Solid runtime or a renderer of it.
fn is_dom_source(source: &str) -> bool {
    let mut parts = source.split('/');
    let first = parts.next().unwrap_or_default();
    let name = if first.starts_with('@') { parts.next().unwrap_or_default() } else { first };
    name == "solid" || name.starts_with("solid-")
}

/// Whether `specifier` imports `package` or a path inside it.
fn is_from(specifier: &str, package: &str) -> bool {
    specifier.strip_prefix(package).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn import_side(tree: &SyntaxNode) -> Option<bool> {
    let imports = imported_names(tree);
    let from = |package: &str| imports.iter().any(|import| is_from(&import.specifier, package));
    side(from(SOLID), VIRTUAL.iter().any(|package| from(package)))
}

/// The source that a `@jsxImportSource` comment names, among the comments before the code, the
/// only ones the compiler reads.
fn pragma(text: &str) -> Option<&str> {
    let mut rest = text.trim_start_matches('\u{feff}');
    if rest.starts_with("#!") {
        rest = rest.split_once('\n').map_or("", |(_, after)| after);
    }
    loop {
        rest = rest.trim_start();
        if let Some(line) = rest.strip_prefix("//") {
            rest = line.split_once('\n').map_or("", |(_, after)| after);
            continue;
        }
        let (comment, after) = rest.strip_prefix("/*")?.split_once("*/")?;
        if let Some((_, named)) = comment.split_once(PRAGMA) {
            return named.split_whitespace().next();
        }
        rest = after;
    }
}

fn config_side(text: &str) -> Option<bool> {
    let config = tsconfig_text::parse(text)?;
    let options = config.entries("compilerOptions");
    match &options.iter().find(|member| member.key == "jsxImportSource")?.value {
        Value::Text(source) => Some(is_dom_source(source)),
        _ => None,
    }
}

fn dependency_side(text: &str) -> Option<bool> {
    let manifest: NodeManifest = tsconfig_text::parse(text)?;
    let depends = |package: &str| {
        DEPENDENCY_SECTIONS
            .iter()
            .any(|section| manifest.entries(section).iter().any(|member| member.key == package))
    };
    side(depends(SOLID), VIRTUAL.iter().any(|package| depends(package)))
}
