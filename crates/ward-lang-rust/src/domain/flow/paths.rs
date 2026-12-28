//! The module path of a file and of the paths it calls, so that the taint analysis can follow a call of a
//! free function into another file of the crate. A free function is named by its module, and a call by the
//! module its path resolves to: `crate`, `self`, `super`, a child module, another crate of the project or
//! a name that `use` brings in. A path out of the project, a glob import and a name that the body binds
//! itself resolve to nothing.

use crate::domain::dependency::{RustCrate, module_in};
use crate::domain::trees::{child, children, is_token, name, text};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;

const SOURCES: &str = "src";
const MANIFEST: &str = "Cargo.toml";
/// Names that a path means as the libraries of Rust, whatever a package of the project is called.
const LIBRARIES: [&str; 3] = ["std", "core", "alloc"];
const MODULE: &str = "module";
/// The items that declare a type.
const TYPE_ITEMS: [&str; 5] = ["structStruct", "tupleStruct", "enumeration", "union_", "trait_"];
/// The paths that a type or a call writes.
const PATHS: [&str; 2] = ["typePath", "pathExpression"];
const FUNCTION: &str = "function_";
/// The items whose own items are not items of the module around them.
const OWN_ITEMS: [&str; 5] = [MODULE, FUNCTION, "trait_", "inherentImpl", "traitImpl"];

/// What the names of one module or body mean. The sets are shared by the scopes of a file and copied
/// only where a module or a body adds to them.
#[derive(Clone)]
pub(super) struct Scope {
    /// What the paths of the module name.
    imports: Imports,
    /// Which types the file can mean by a name are the project's.
    types: FileTypes,
    /// The names that the bodies around bind, which hide an imported function.
    bound: Rc<HashSet<String>>,
    /// The free functions of the file, which the analysis follows by their names.
    functions: Rc<HashSet<String>>,
    /// Whether the file is a module of a crate, so that its free functions are named by it.
    linked: bool,
    /// Whether the project is known, so a call says where it may declare what it calls.
    project: bool,
}

impl Scope {
    /// The scope of the file at `path`. A file that is no module of a crate under `src` is not
    /// linked: it names its types, and no free function by a module. The `crates` of the project
    /// are given only where it is known.
    pub(super) fn of_file(path: &str, tree: &SyntaxNode, crates: Option<&BTreeMap<String, String>>) -> Self {
        let found = module_of(path);
        let linked = found.is_some();
        let module = found.unwrap_or_else(|| vec![String::new()]);
        let mut functions = HashSet::new();
        free_functions(tree, &mut functions);
        let project = crates.is_some();
        let mut imports = Imports::new(module, crates.cloned().unwrap_or_default());
        imports.read_items(tree);
        let types = FileTypes::of(tree, &imports);
        Self { imports, types, bound: Rc::default(), functions: Rc::new(functions), linked, project }
    }

    pub(super) const fn linked(&self) -> bool {
        self.linked
    }

    pub(super) const fn knows_project(&self) -> bool {
        self.project
    }

    /// The scope inside the inline module `node`.
    pub(super) fn inline(&self, node: &SyntaxNode) -> Self {
        Self { imports: self.imports.inline(node), bound: Rc::default(), ..self.clone() }
    }

    /// The scope inside a function or closure with these parameters and body.
    pub(super) fn body(&self, parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> Self {
        let mut scope = self.clone();
        let mut bound = HashSet::new();
        parameters.into_iter().chain([body]).for_each(|node| bindings(node, &mut bound));
        if !bound.is_empty() {
            Rc::make_mut(&mut scope.bound).extend(bound);
        }
        uses(body, &[FUNCTION, MODULE]).into_iter().for_each(|tree| scope.imports.import(tree, &[]));
        scope
    }

    /// The owner of the free functions of this module.
    pub(super) fn owner(&self) -> String {
        self.imports.owner()
    }

    /// The name under which the project may declare the type that a path writes as `name` after
    /// `prefix`; none for a type out of the project.
    pub(super) fn type_of_path(&self, prefix: &[&str], name: &str) -> Option<String> {
        if prefix.is_empty() {
            return self.types.own_type(name, &self.imports);
        }
        let prefix: Vec<String> = prefix.iter().map(|segment| (*segment).to_owned()).collect();
        self.imports.resolve(&prefix).map(|_| name.to_owned())
    }

    /// The same for the type of a receiver, of which only the name is known.
    pub(super) fn type_of_value(&self, name: &str) -> Option<String> {
        self.types.of_value(name, &self.imports)
    }

    /// The first name of `path` when it is a path out of the project: one through a crate that is
    /// not of the project, or a function that a `use` brought from one.
    pub(super) fn outside_start(&self, path: &str) -> Option<String> {
        let segments: Vec<String> = path.split("::").map(str::to_owned).collect();
        let first = segments.first().filter(|first| first.starts_with(char::is_lowercase))?;
        let outside = match segments.len() {
            1 => !self.bound.contains(first) && self.imports.is_from_outside(first),
            length => self.imports.resolve(&segments[..length - 1]).is_none(),
        };
        outside.then(|| first.clone())
    }

    /// The owner of the function of the file that a bare call of `called` names.
    pub(super) fn declaring(&self, called: &str) -> Option<String> {
        (self.functions.contains(called) && !self.bound.contains(called)).then(|| self.owner())
    }

    /// The owner and the name of the free function of the crate that the call of `callee` names.
    pub(super) fn called(&self, callee: &str) -> Option<(String, String)> {
        if !self.linked {
            return None;
        }
        let mut segments: Vec<String> = callee.split("::").map(str::to_owned).collect();
        while segments.last().is_some_and(String::is_empty) {
            segments.pop();
        }
        let last = segments.pop()?;
        let path = if segments.is_empty() { self.imported(&last)? } else { self.imports.function(&segments, last)? };
        let (function, module) = path.split_last()?;
        // A capitalized name is a tuple struct or a variant.
        (!function.starts_with(char::is_uppercase)).then(|| (module.join("/"), function.clone()))
    }

    /// The path of the function that a bare call of `called` names, when `use` brought it in.
    fn imported(&self, called: &str) -> Option<Vec<String>> {
        if self.bound.contains(called) || self.functions.contains(called) {
            return None;
        }
        self.imports.path_of(called)
    }
}

/// What the paths of one module mean: where it is, and what its modules and `use`s name.
#[derive(Clone)]
struct Imports {
    /// The directory that holds the crate root, which tells the modules of two crates apart, then the
    /// module below it.
    module: Vec<String>,
    /// The roots of the crates of the project, by the name that a path writes.
    crates: Rc<BTreeMap<String, String>>,
    /// The names that `use` brings in: a path like `module`, or none for a path out of the project.
    names: Rc<HashMap<String, Option<Vec<String>>>>,
    /// The modules declared in this module.
    modules: Rc<HashSet<String>>,
    /// Whether a `use` brings every name of a path out of the project.
    outside_glob: bool,
}

impl Imports {
    fn new(module: Vec<String>, crates: BTreeMap<String, String>) -> Self {
        Self { module, crates: Rc::new(crates), names: Rc::default(), modules: Rc::default(), outside_glob: false }
    }

    /// What the paths of the inline module `node` mean.
    fn inline(&self, node: &SyntaxNode) -> Self {
        let mut inner = Self { names: Rc::default(), modules: Rc::default(), outside_glob: false, ..self.clone() };
        inner.module.extend(child(node, "identifier").map(name));
        node.children.iter().for_each(|item| inner.read_items(item));
        inner
    }

    fn owner(&self) -> String {
        self.module.join("/")
    }

    /// The path that a `use` gives `name`, when it is one of the project.
    fn path_of(&self, name: &str) -> Option<Vec<String>> {
        self.names.get(name)?.clone()
    }

    /// Whether a `use` brought `name` from out of the project.
    fn is_from_outside(&self, name: &str) -> bool {
        matches!(self.names.get(name), Some(None))
    }

    /// The path of the function `last` in the module that `segments` names; none for a type.
    fn function(&self, segments: &[String], last: String) -> Option<Vec<String>> {
        if segments.last().is_some_and(|segment| segment.starts_with(char::is_uppercase)) {
            return None;
        }
        let mut path = self.resolve(segments)?;
        path.push(last);
        Some(path)
    }

    /// The path that `segments` names; none for a path out of the project.
    fn resolve(&self, segments: &[String]) -> Option<Vec<String>> {
        let first = segments.first()?.as_str();
        let supers = segments.iter().take_while(|segment| *segment == "super").count();
        let (mut path, skipped) = match first {
            "crate" => (self.module[..1].to_vec(), 1),
            "self" => (self.module.clone(), 1),
            "super" => (self.module[..self.module.len().checked_sub(supers).filter(|left| *left > 0)?].to_vec(), supers),
            _ if self.modules.contains(first) => (self.module.clone(), 0),
            _ => match self.names.get(first) {
                Some(imported) => (imported.clone()?, 1),
                None => (vec![self.crates.get(first)?.clone()], 1),
            },
        };
        path.extend_from_slice(&segments[skipped..]);
        Some(path)
    }

    /// The modules and imports that the items at or below `node` declare for this module.
    fn read_items(&mut self, node: &SyntaxNode) {
        let mut declared = Vec::new();
        modules(node, &mut declared);
        if !declared.is_empty() {
            Rc::make_mut(&mut self.modules).extend(declared);
        }
        uses(node, &OWN_ITEMS).into_iter().for_each(|tree| self.import(tree, &[]));
    }

    fn import(&mut self, tree: &SyntaxNode, prefix: &[String]) {
        let written = child(tree, "simplePath");
        let mut segments = prefix.to_vec();
        segments.extend(written.into_iter().flat_map(|path| children(path, "simplePathSegment").map(text)));
        if tree.children.iter().any(|c| is_token(c, "'{'")) {
            children(tree, "useTree").for_each(|inner| self.import(inner, &segments));
            return;
        }
        if tree.children.iter().any(|c| is_token(c, "'*'")) {
            self.outside_glob |= !segments.is_empty() && self.resolve(&segments).is_none();
            return;
        }
        if written.is_none() {
            return;
        }
        if segments.len() > 1 && segments.last().is_some_and(|last| last == "self") {
            segments.pop();
        }
        let alias = child(tree, "identifier").map(name).or_else(|| segments.last().cloned());
        if let Some(alias) = alias {
            let path = self.resolve(&segments);
            Rc::make_mut(&mut self.names).insert(alias, path);
        }
    }
}

/// The types that a file declares and those it writes as from out of the project.
#[derive(Clone)]
struct FileTypes {
    /// The types that the file declares.
    declared: Rc<HashSet<String>>,
    /// The type names that the file writes after a path out of the project.
    outside: Rc<HashSet<String>>,
}

impl FileTypes {
    fn of(tree: &SyntaxNode, imports: &Imports) -> Self {
        let mut types = Self { declared: Rc::new(declared_types(tree)), outside: Rc::default() };
        types.read_paths(tree, imports);
        types
    }

    /// The type of the project that a value of the type called `name` can be: none when the file
    /// writes a type of that name after a path out of the project.
    fn of_value(&self, name: &str, imports: &Imports) -> Option<String> {
        if self.outside.contains(name) { None } else { self.own_type(name, imports) }
    }

    /// A `use` says where a name is from; else it is a type of the file, or one that no glob out of
    /// the project can have brought in.
    fn own_type(&self, name: &str, imports: &Imports) -> Option<String> {
        match imports.names.get(name) {
            Some(path) => path.as_ref()?.last().cloned(),
            None => (self.declared.contains(name) || !imports.outside_glob).then(|| name.to_owned()),
        }
    }

    /// The type names that the paths at or below `node` write after a crate that is not of the
    /// project.
    fn read_paths(&mut self, node: &SyntaxNode, imports: &Imports) {
        if PATHS.contains(&node.kind.as_str()) {
            let written = text(node);
            let segments: Vec<String> = written.split("::").map(str::to_owned).collect();
            for (at, segment) in segments.iter().enumerate().skip(1) {
                let from_module = segments[0].starts_with(char::is_lowercase);
                if from_module && segment.starts_with(char::is_uppercase) && imports.resolve(&segments[..at]).is_none() {
                    Rc::make_mut(&mut self.outside).insert(segment.split('<').next().unwrap_or(segment).to_owned());
                }
            }
        }
        node.children.iter().for_each(|c| self.read_paths(c, imports));
    }
}

/// The source directory of the crate of the file at `path`, then its module below it.
fn module_of(path: &str) -> Option<Vec<String>> {
    let parts: Vec<&str> = path.split('/').collect();
    let at = parts.iter().rposition(|part| *part == SOURCES).filter(|at| at + 1 < parts.len())?;
    let directory = parts[..=at].join("/");
    let krate = RustCrate { name: String::new(), source_directory: directory.clone() };
    let mut module = vec![owner_of_directory(&directory)];
    module.extend(module_in(&krate, &parts[at + 1..].join("/"))?.segments);
    Some(module)
}

/// The source directory of a crate as an owner writes it: no `.`, which the engine reads as the end
/// of a package, and no `:` or `#`, which end an owner.
fn owner_of_directory(directory: &str) -> String {
    directory.chars().map(|c| if ".:#(".contains(c) { '_' } else { c }).collect()
}

/// The root of each crate of the project, by the name that a path writes, from its manifests. A name
/// that two packages share is left out.
pub(super) fn crate_roots(files: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut roots: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (path, text) in files {
        let Some(directory) = path.strip_suffix(MANIFEST).filter(|directory| directory.is_empty() || directory.ends_with('/')) else {
            continue;
        };
        let Some(name) = package_name(text).filter(|name| !LIBRARIES.contains(&name.as_str())) else {
            continue;
        };
        let root = owner_of_directory(&format!("{directory}{SOURCES}"));
        roots.entry(name).and_modify(|known| *known = None).or_insert(Some(root));
    }
    roots.into_iter().filter_map(|(name, root)| Some((name, root?))).collect()
}

fn package_name(manifest: &str) -> Option<String> {
    let table: toml::Table = manifest.parse().ok()?;
    Some(table.get("package")?.get("name")?.as_str()?.replace('-', "_"))
}

/// The `useTree` of each `use` at or below `node`, not looking into the kinds of `closed`.
fn uses<'a>(node: &'a SyntaxNode, closed: &[&str]) -> Vec<&'a SyntaxNode> {
    if node.kind == "useDeclaration" {
        return child(node, "useTree").into_iter().collect();
    }
    node.children.iter().filter(|c| !closed.contains(&c.kind.as_str())).flat_map(|c| uses(c, closed)).collect()
}

/// The names of the modules declared at or below `node`, not those inside them.
fn modules(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == MODULE {
        found.extend(child(node, "identifier").map(name));
    } else if !OWN_ITEMS.contains(&node.kind.as_str()) {
        node.children.iter().for_each(|c| modules(c, found));
    }
}

/// The names of the functions of the file that are items of a module.
fn free_functions(node: &SyntaxNode, found: &mut HashSet<String>) {
    if node.kind == FUNCTION {
        found.extend(child(node, "identifier").map(name));
    } else if node.kind == MODULE || !OWN_ITEMS.contains(&node.kind.as_str()) {
        node.children.iter().for_each(|c| free_functions(c, found));
    }
}

/// The names of the types declared at or below `node`.
fn declared_types(node: &SyntaxNode) -> HashSet<String> {
    let mut found: HashSet<String> = node.children.iter().flat_map(declared_types).collect();
    if TYPE_ITEMS.contains(&node.kind.as_str()) {
        found.extend(child(node, "identifier").map(name));
    }
    found
}

/// The names that patterns and nested functions bind at or below `node`.
fn bindings(node: &SyntaxNode, found: &mut HashSet<String>) {
    if matches!(node.kind.as_str(), "identifierPattern" | FUNCTION) {
        found.extend(child(node, "identifier").map(name));
    }
    node.children.iter().for_each(|c| bindings(c, found));
}
