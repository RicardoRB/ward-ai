//! Names of a Java file: its imports and how a written name becomes a binary name.

use super::syntax::{child, children, has_token, text};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const JAVA_LANG: &str = "java.lang";

/// The package and the type imports of a file.
#[derive(Debug, Default)]
pub(super) struct Imports {
    pub package: String,
    /// Simple name to dotted name of the single-type imports.
    pub single: HashMap<String, String>,
    /// The packages and classes imported with `.*`.
    pub on_demand: Vec<String>,
}

impl Imports {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let package = child(root, "packageDeclaration")
            .and_then(|p| child(p, "qualifiedName"))
            .map(text)
            .unwrap_or_default();
        let mut imports = Self {
            package,
            ..Self::default()
        };
        for declaration in children(root, "importDeclaration") {
            let Some(name) = child(declaration, "qualifiedName").map(text) else {
                continue;
            };
            if has_token(declaration, "static") {
                continue;
            }
            if has_token(declaration, "*") {
                imports.on_demand.push(name);
            } else {
                let simple = name.rsplit('.').next().unwrap_or("").to_owned();
                imports.single.insert(simple, name);
            }
        }
        imports
    }
}

/// `package.Name`, or `Name` in the default package.
pub(super) fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_owned()
    } else {
        format!("{package}.{name}")
    }
}

/// The part of a binary name after the last `.` or `$`.
pub(super) fn simple_name(binary: &str) -> &str {
    binary.rsplit(['.', '$']).next().unwrap_or(binary)
}

/// Tells whether a class of a binary name exists.
pub(super) type Exists<'a> = &'a dyn Fn(&str) -> bool;

/// The names a place in a file can use: imports, enclosing classes and type variables.
#[derive(Clone)]
pub(super) struct TypeScope<'a> {
    imports: &'a Imports,
    enclosing: Vec<String>,
    variables: HashSet<String>,
    exists: Exists<'a>,
}

impl<'a> TypeScope<'a> {
    pub(super) fn new(imports: &'a Imports, exists: Exists<'a>) -> Self {
        Self {
            imports,
            enclosing: Vec::new(),
            variables: HashSet::new(),
            exists,
        }
    }

    pub(super) fn in_class(&self, binary: &str, names: &[String]) -> Self {
        let mut next = self.with_variables(names);
        next.enclosing.insert(0, binary.to_owned());
        next
    }

    pub(super) fn with_variables(&self, names: &[String]) -> Self {
        let mut next = self.clone();
        next.variables.extend(names.iter().cloned());
        next
    }

    /// The imports of the file.
    pub(super) const fn imports(&self) -> &'a Imports {
        self.imports
    }

    pub(super) fn is_variable(&self, name: &str) -> bool {
        self.variables.contains(name)
    }

    pub(super) fn resolve(&self, segments: &[String]) -> Option<String> {
        let first = segments.first()?;
        match self.resolve_simple(first) {
            Some(owner) => self.members(&owner, &segments[1..]),
            None => self.binary_of(&segments.join(".")),
        }
    }

    fn members(&self, owner: &str, names: &[String]) -> Option<String> {
        let mut current = owner.to_owned();
        for name in names {
            current = format!("{current}${name}");
            if !(self.exists)(&current) {
                return None;
            }
        }
        Some(current)
    }

    fn resolve_simple(&self, name: &str) -> Option<String> {
        if let Some(enclosed) = self.enclosed(name) {
            return Some(enclosed);
        }
        let via_import = self
            .imports
            .single
            .get(name)
            .and_then(|imported| self.binary_of(imported));
        if via_import.is_some() {
            return via_import;
        }
        let same_package = qualified(&self.imports.package, name);
        if (self.exists)(&same_package) {
            return Some(same_package);
        }
        let on_demand = self
            .imports
            .on_demand
            .iter()
            .find_map(|container| self.binary_of(&format!("{container}.{name}")));
        let implicit = format!("{JAVA_LANG}.{name}");
        on_demand.or_else(|| (self.exists)(&implicit).then_some(implicit))
    }

    fn enclosed(&self, name: &str) -> Option<String> {
        self.enclosing.iter().find_map(|outer| {
            if simple_name(outer) == name {
                return Some(outer.clone());
            }
            let nested = format!("{outer}${name}");
            (self.exists)(&nested).then_some(nested)
        })
    }

    /// The binary name of a dotted name: the longest package prefix that leaves a class.
    pub(super) fn binary_of(&self, dotted: &str) -> Option<String> {
        let parts: Vec<&str> = dotted.split('.').collect();
        (0..parts.len()).rev().find_map(|start| {
            let candidate = qualified(&parts[..start].join("."), &parts[start..].join("$"));
            (self.exists)(&candidate).then_some(candidate)
        })
    }
}
