//! Resolves the type names written in a Java file to qualified names, through its imports, the
//! `java.lang` types, the wildcard imports of the JDK packages Ward knows and its own package.

use super::syntax::{child_of, parts, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;
use ward_analysis_api::domain::ir::SyntaxNode;

const CATALOG: &str = include_str!("jdk_types.txt");
const JAVA_LANG: [&str; 24] = [
    "Object",
    "String",
    "StringBuilder",
    "Runtime",
    "System",
    "Math",
    "Thread",
    "Class",
    "Integer",
    "Long",
    "Boolean",
    "Character",
    "Byte",
    "Short",
    "Double",
    "Float",
    "Exception",
    "RuntimeException",
    "Throwable",
    "Error",
    "IllegalArgumentException",
    "IllegalStateException",
    "NullPointerException",
    "ProcessBuilder",
];
const PRIMITIVES: [&str; 9] = [
    "boolean", "byte", "char", "short", "int", "long", "float", "double", "void",
];

fn jdk_types() -> &'static BTreeMap<String, BTreeSet<String>> {
    static TYPES: OnceLock<BTreeMap<String, BTreeSet<String>>> = OnceLock::new();
    TYPES.get_or_init(|| {
        let mut types: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut current = String::new();
        for line in CATALOG.lines() {
            if let Some(package) = line.strip_suffix(':') {
                current = package.trim().to_owned();
                types.entry(current.clone()).or_default();
            } else {
                types
                    .entry(current.clone())
                    .or_default()
                    .extend(line.split_whitespace().map(str::to_owned));
            }
        }
        types
    })
}

fn find_in_packages(simple: &str, packages: &[String]) -> Option<String> {
    packages
        .iter()
        .find(|package| {
            jdk_types()
                .get(*package)
                .is_some_and(|set| set.contains(simple))
        })
        .map(|package| format!("{package}.{simple}"))
}

/// The names a file imports and the package it declares.
#[derive(Debug, Clone, Default)]
pub(super) struct TypeNames {
    imports: HashMap<String, String>,
    wildcards: Vec<String>,
    package: String,
}

fn name_of(node: &SyntaxNode) -> String {
    child_of(node, "qualifiedName")
        .map(text)
        .unwrap_or_default()
        .split_whitespace()
        .collect()
}

fn erased(written: &str) -> String {
    let compact: String = written.split_whitespace().collect();
    let raw = compact.split('<').next().unwrap_or("");
    raw.replace("[]", "")
}

impl TypeNames {
    /// Whether an import binds one of `names` to something outside the `kotlin` packages.
    pub(crate) fn imports_assert(&self, names: &[&str]) -> bool {
        names.iter().any(|name| self.imports.get(*name).is_some_and(|full| !full.starts_with("kotlin.")))
    }

    pub(crate) fn package(&self) -> &str {
        &self.package
    }

    /// Whether a top-level declaration of `package` is in reach without an import of its name.
    pub(crate) fn sees(&self, package: &str) -> bool {
        self.package == package || self.wildcards.iter().any(|wildcard| wildcard == package)
    }

    /// Whether a wildcard import brings a package that is none of `libraries` and inside none.
    pub(crate) fn wildcard_outside(&self, libraries: &[&str]) -> bool {
        let inside = |package: &str, library: &str| {
            package.strip_prefix(library).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        self.wildcards.iter().any(|package| !libraries.iter().any(|library| inside(package, library)))
    }

    /// The names declared by the children of `root`.
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut names = Self::default();
        for child in &root.children {
            if child.kind == "importDeclaration" {
                names.add_import(child);
            } else if child.kind == "packageDeclaration" {
                names.package = name_of(child);
            }
        }
        names
    }

    fn add_import(&mut self, node: &SyntaxNode) {
        let texts: Vec<String> = parts(node).into_iter().map(text).collect();
        let name = name_of(node);
        if name.is_empty() || texts.iter().any(|t| t == "static") {
            return;
        }
        if texts.iter().any(|t| t == "*") {
            self.wildcards.push(name);
        } else {
            let simple = name.rsplit('.').next().unwrap_or("").to_owned();
            self.imports.insert(simple, name);
        }
    }

    /// The names a file of another JVM language declares.
    pub(super) const fn from_parts(
        imports: HashMap<String, String>,
        wildcards: Vec<String>,
        package: String,
    ) -> Self {
        Self {
            imports,
            wildcards,
            package,
        }
    }

    /// The qualified names an annotation written by `written` may have: the imported one, or the
    /// name itself and the name in each wildcard package.
    pub(super) fn annotation_candidates(&self, written: &str) -> Vec<String> {
        if self.imports.contains_key(written) || written.contains('.') {
            return vec![self.annotation(written)];
        }
        std::iter::once(written.to_owned())
            .chain(self.wildcards.iter().map(|wildcard| format!("{wildcard}.{written}")))
            .collect()
    }

    pub(super) fn package_name(&self) -> &str {
        &self.package
    }

    /// The qualified name of a written type, none for a primitive.
    pub(super) fn resolve(&self, written: &str) -> Option<String> {
        let simple = erased(written);
        if PRIMITIVES.contains(&simple.as_str()) {
            return None;
        }
        if simple.contains('.') {
            return Some(simple);
        }
        if let Some(imported) = self.imports.get(&simple) {
            return Some(imported.clone());
        }
        if JAVA_LANG.contains(&simple.as_str()) {
            return Some(format!("java.lang.{simple}"));
        }
        if let Some(found) = find_in_packages(&simple, &self.wildcards) {
            return Some(found);
        }
        Some(if self.package.is_empty() {
            simple
        } else {
            format!("{}.{simple}", self.package)
        })
    }

    /// The type a qualifier names when it starts with a capital and has no dot.
    pub(super) fn resolve_type_name(&self, qualifier: &str) -> Option<String> {
        let capital = qualifier.chars().next().is_some_and(char::is_uppercase);
        if qualifier.is_empty() || qualifier.contains('.') || !capital {
            return None;
        }
        self.resolve(qualifier)
    }

    /// The qualified name of an annotation written by its simple name.
    pub(super) fn annotation(&self, written: &str) -> String {
        self.imports
            .get(written)
            .cloned()
            .unwrap_or_else(|| written.to_owned())
    }
}
