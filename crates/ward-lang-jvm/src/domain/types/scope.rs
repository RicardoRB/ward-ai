//! Resolves the names a unit writes to binary names: type variables, nested classes, imports, the
//! package and `java.lang`.
use super::jtype::JType;
use super::model::TypeParam;
use super::syntax::{child, children, has_token, text};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Tells whether a class of this binary name exists.
pub(super) type Exists<'a> = &'a dyn Fn(&str) -> bool;

/// The package and imports of a unit.
#[derive(Debug, Default)]
pub(super) struct Imports {
    pub package: String,
    single: HashMap<String, String>,
    on_demand: Vec<String>,
    static_single: HashMap<String, Vec<String>>,
    static_on_demand: Vec<String>,
}

impl Imports {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut imports = Self {
            package: child(root, "packageDeclaration")
                .and_then(|node| child(node, "qualifiedName"))
                .map(text)
                .unwrap_or_default(),
            ..Self::default()
        };
        for node in children(root, "importDeclaration") {
            let Some(name) = child(node, "qualifiedName").map(text) else { continue };
            imports.add(&name, has_token(node, "*"), has_token(node, "static"));
        }
        imports
    }

    /// The imports of a Kotlin file: its package, its single imports by simple name and the
    /// containers of its wildcard imports. Kotlin has no static imports.
    pub(super) fn kotlin(package: String, single: HashMap<String, String>, on_demand: Vec<String>) -> Self {
        Self { package, single, on_demand, ..Self::default() }
    }

    /// The packages and types that imports on demand name, static ones left out.
    pub(super) fn on_demand(&self) -> &[String] {
        &self.on_demand
    }

    /// The full name a single-type import gives to a simple name.
    pub(super) fn single_import(&self, simple: &str) -> Option<String> {
        self.single.get(simple).cloned()
    }

    fn add(&mut self, name: &str, wildcard: bool, is_static: bool) {
        let (owner, simple) = name.rsplit_once('.').unwrap_or(("", name));
        match (wildcard, is_static) {
            (true, true) => self.static_on_demand.push(name.to_owned()),
            (true, false) => self.on_demand.push(name.to_owned()),
            (false, true) => self.static_single.entry(simple.to_owned()).or_default().push(owner.to_owned()),
            (false, false) => {
                self.single.insert(simple.to_owned(), name.to_owned());
            }
        }
    }

    /// The binary name `name` has by the imports, the package and `java.lang`, in that order.
    fn resolve(&self, exists: Exists<'_>, name: &str) -> Option<String> {
        self.single
            .get(name)
            .and_then(|dotted| binary_of(exists, dotted))
            .or_else(|| {
                let same = qualified(&self.package, name);
                exists(&same).then_some(same)
            })
            .or_else(|| self.on_demand.iter().find_map(|container| binary_of(exists, &format!("{container}.{name}"))))
            .or_else(|| {
                let implicit = format!("java.lang.{name}");
                exists(&implicit).then_some(implicit)
            })
    }
}

/// What a name can mean at one place in a unit.
#[derive(Debug, Clone)]
pub(super) struct TypeScope {
    imports: Arc<Imports>,
    enclosing: Vec<String>,
    variables: HashMap<String, Option<JType>>,
    null_admitting: HashSet<String>,
}

impl TypeScope {
    pub(super) fn new(imports: Imports) -> Self {
        Self { imports: Arc::new(imports), enclosing: Vec::new(), variables: HashMap::new(), null_admitting: HashSet::new() }
    }

    pub(super) fn package(&self) -> &str {
        &self.imports.package
    }

    /// The binary names of the classes around this place, innermost first.
    pub(super) fn enclosing(&self) -> &[String] {
        &self.enclosing
    }

    pub(super) fn in_class(&self, binary: &str, params: &[TypeParam]) -> Self {
        let mut inner = self.with_type_params(params);
        inner.enclosing.insert(0, binary.to_owned());
        inner
    }

    pub(super) fn with_type_params(&self, params: &[TypeParam]) -> Self {
        let mut inner = self.clone();
        for param in params {
            inner.variables.insert(param.name.clone(), param.bounds.first().cloned());
            // The new variable hides one of the same name around it.
            inner.null_admitting.remove(&param.name);
        }
        inner
    }

    /// This scope where the type variables `names` admit null.
    pub(super) fn admitting_null(mut self, names: Vec<String>) -> Self {
        self.null_admitting.extend(names);
        self
    }

    pub(super) fn admits_null(&self, variable: &str) -> bool {
        self.null_admitting.contains(variable)
    }

    pub(super) fn is_variable(&self, name: &str) -> bool {
        self.variables.contains_key(name)
    }

    /// The full name a single-type import gives to a written annotation or type name.
    pub(super) fn single_import(&self, simple: &str) -> Option<String> {
        self.imports.single_import(simple)
    }

    /// The first bound of each type variable in scope.
    pub(super) fn bounds(&self) -> &HashMap<String, Option<JType>> {
        &self.variables
    }

    /// The binary name the written segments name, such as `Map.Entry` or `java.util.List`.
    pub(super) fn resolve(&self, exists: Exists<'_>, segments: &[&str]) -> Option<String> {
        let (first, rest) = segments.split_first()?;
        match self.enclosed(exists, first).or_else(|| self.imports.resolve(exists, first)) {
            Some(found) => members(&found, rest, exists),
            None => binary_of(exists, &segments.join(".")),
        }
    }

    fn enclosed(&self, exists: Exists<'_>, name: &str) -> Option<String> {
        self.enclosing.iter().find_map(|outer| {
            let nested = format!("{outer}${name}");
            if simple_name(outer) == name {
                Some(outer.clone())
            } else {
                exists(&nested).then_some(nested)
            }
        })
    }

    /// The classes whose static member `name` is imported.
    pub(super) fn static_owners(&self, exists: Exists<'_>, name: &str) -> Vec<String> {
        let declared = self.imports.static_single.get(name).into_iter().flatten();
        declared.chain(&self.imports.static_on_demand).filter_map(|owner| binary_of(exists, owner)).collect()
    }
}

pub(super) fn qualified(package: &str, name: &str) -> String {
    if package.is_empty() { name.to_owned() } else { format!("{package}.{name}") }
}

pub(super) fn simple_name(binary: &str) -> &str {
    binary.rsplit(['.', '$']).next().unwrap_or(binary)
}

fn members(owner: &str, names: &[&str], exists: Exists<'_>) -> Option<String> {
    names.iter().try_fold(owner.to_owned(), |current, name| {
        let nested = format!("{current}${name}");
        exists(&nested).then_some(nested)
    })
}

/// The binary name of a dotted name: the longest package prefix that makes a class.
pub(super) fn binary_of(exists: Exists<'_>, dotted: &str) -> Option<String> {
    let parts: Vec<&str> = dotted.split('.').collect();
    (0..parts.len()).rev().find_map(|start| {
        let candidate = qualified(&parts[..start].join("."), &parts[start..].join("$"));
        exists(&candidate).then_some(candidate)
    })
}
