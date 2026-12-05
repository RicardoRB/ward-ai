//! Resolves Python imports the way grimp does, which is how Import Linter builds its graph.
//! `import a.b` targets module `a.b`. `from a.b import c` targets `a.b.c` when that module exists
//! and `a.b` otherwise. A relative import resolves against the importing module's package and
//! produces no edge when it climbs above the top-level package. An import of a module no file
//! provides produces no edge.

use std::collections::HashMap;
use ward_analysis_api::domain::ir::{DependencyEdge, FileSummary, Reference};
use ward_analysis_api::domain::port::DependencyResolver;

const PYTHON_SUFFIX: &str = ".py";
const INIT: &str = "__init__";
/// Positions of the fields of a `from:<level>:<module>:<name>` specifier.
const FIELDS: usize = 4;

/// The module a file is, and whether it is a package (`__init__.py`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonModule {
    /// The dotted name.
    pub name: String,
    /// Whether the file is the `__init__.py` of a package.
    pub package: bool,
}

/// The source roots of a Python project. A file's module name is its path below the deepest root
/// that contains it, so `src/shop/price.py` under root `src/` is module `shop.price`. A file under
/// no root has no module name.
#[derive(Debug, Clone)]
pub struct PythonProjectLayout {
    roots: Vec<String>,
}

impl PythonProjectLayout {
    /// The layout of `roots`, each a directory path ending in `/`, or the empty string for the
    /// project root.
    ///
    /// # Panics
    /// Panics when a root is neither empty nor ends with `/`, which is a programming error.
    #[must_use]
    pub fn new(roots: Vec<String>) -> Self {
        assert!(
            roots.iter().all(|root| root.is_empty() || root.ends_with('/')),
            "source root must end with /"
        );
        Self { roots }
    }

    /// The module of a file, or none when no root contains it or the path is not a module name.
    #[must_use]
    pub fn module_of(&self, path: &str) -> Option<PythonModule> {
        let root = self
            .roots
            .iter()
            .filter(|root| path.starts_with(root.as_str()))
            .max_by_key(|root| root.len())?;
        let relative = path
            .get(root.len()..)?
            .strip_suffix(PYTHON_SUFFIX)?;
        let package = relative == INIT || relative.ends_with(&format!("/{INIT}"));
        let dotted = if package {
            relative.rfind('/').map_or("", |slash| &relative[..slash])
        } else {
            relative
        };
        is_module_name(dotted).then(|| PythonModule {
            name: dotted.replace('/', "."),
            package,
        })
    }
}

/// Every segment is an identifier, so a directory such as `my-tool` is not a module.
fn is_module_name(dotted: &str) -> bool {
    !dotted.is_empty() && dotted.split('/').all(crate::domain::syntax::is_identifier)
}

/// Resolves the imports of the files of a project into edges.
#[derive(Debug, Clone)]
pub struct PythonDependencyResolver {
    layout: PythonProjectLayout,
}

impl PythonDependencyResolver {
    /// The resolver for a project's source roots.
    #[must_use]
    pub const fn new(layout: PythonProjectLayout) -> Self {
        Self { layout }
    }

    /// Picks the file for a module that two files both claim, such as `x.py` and `x/__init__.py`:
    /// the package wins, and otherwise the smaller path, so the order of the input does not matter.
    fn preferred(&self, existing: String, candidate: String) -> String {
        let candidate_package = self.is_package_file(&candidate);
        if candidate_package != self.is_package_file(&existing) {
            return if candidate_package { candidate } else { existing };
        }
        if candidate < existing { candidate } else { existing }
    }

    fn is_package_file(&self, path: &str) -> bool {
        self.layout.module_of(path).is_some_and(|module| module.package)
    }
}

impl DependencyResolver for PythonDependencyResolver {
    fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        let mut owners: HashMap<&str, PythonModule> = HashMap::new();
        let mut files: HashMap<String, String> = HashMap::new();
        for summary in summaries {
            if let Some(module) = self.layout.module_of(&summary.path) {
                let merged = match files.remove(&module.name) {
                    Some(existing) => self.preferred(existing, summary.path.clone()),
                    None => summary.path.clone(),
                };
                files.insert(module.name.clone(), merged);
                owners.insert(summary.path.as_str(), module);
            }
        }
        let mut edges = Vec::new();
        for summary in summaries {
            let owner = owners.get(summary.path.as_str());
            for reference in &summary.imports {
                if let Some(target) = target(&reference.specifier, owner, &files)
                    .filter(|target| *target != summary.path)
                {
                    edges.push(edge(summary, target, reference));
                }
            }
        }
        edges
    }
}

fn edge(summary: &FileSummary, to: String, reference: &Reference) -> DependencyEdge {
    DependencyEdge {
        from: summary.path.clone(),
        to,
        reference: reference.clone(),
    }
}

fn target(
    specifier: &str,
    owner: Option<&PythonModule>,
    files: &HashMap<String, String>,
) -> Option<String> {
    if let Some(module) = specifier.strip_prefix("abs:") {
        return file_of(module, files);
    }
    let fields: Vec<&str> = specifier.splitn(FIELDS, ':').collect();
    let [_, level, module, name] = fields[..] else {
        return None;
    };
    let base = base(level.parse().ok()?, module, owner)?;
    from_target(&base, name, files)
}

/// The module a `from` import names: the imported submodule if it exists, else the base.
fn from_target(base: &str, name: &str, files: &HashMap<String, String>) -> Option<String> {
    if name == "*" {
        return file_of(base, files);
    }
    file_of(&join(base, name), files).or_else(|| file_of(base, files))
}

/// The absolute module an import at `level` with `module` refers to.
fn base(level: usize, module: &str, owner: Option<&PythonModule>) -> Option<String> {
    if level == 0 {
        return Some(module.to_owned());
    }
    let parts = package_parts(owner?);
    let up = level - 1;
    if up >= parts.len() {
        return None;
    }
    Some(join(&parts[..parts.len() - up].join("."), module))
}

fn package_parts(module: &PythonModule) -> Vec<&str> {
    let package = if module.package {
        module.name.as_str()
    } else {
        module.name.rfind('.').map_or("", |dot| &module.name[..dot])
    };
    if package.is_empty() { Vec::new() } else { package.split('.').collect() }
}

fn file_of(module: &str, files: &HashMap<String, String>) -> Option<String> {
    if module.is_empty() { None } else { files.get(module).cloned() }
}

/// Joins two dotted parts, where either may be empty: `from . import x` has no module.
fn join(base: &str, name: &str) -> String {
    if name.is_empty() {
        base.to_owned()
    } else if base.is_empty() {
        name.to_owned()
    } else {
        format!("{base}.{name}")
    }
}
