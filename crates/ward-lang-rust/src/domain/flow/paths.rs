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
const FUNCTION: &str = "function_";
/// The items whose own items are not items of the module around them.
const OWN_ITEMS: [&str; 5] = [MODULE, FUNCTION, "trait_", "inherentImpl", "traitImpl"];

/// The names that the bundled taint entries match on a call without a receiver or a qualifier; the
/// test `the_library_names_are_those_of_the_bundled_entries` keeps the list.
const LIBRARY_NAMES: [&str; 30] = [
    "Html", "add_raw_template", "batch_execute", "count_documents", "delete_many", "delete_one",
    "eval", "eval_expression", "eval_expression_with_scope", "eval_with_scope", "execute", "execute_batch",
    "find_one", "find_one_and_delete", "find_one_and_replace", "find_one_and_update", "one_off", "prepare",
    "query", "query_as", "query_one", "query_opt", "query_row", "query_scalar",
    "render_template", "search", "sql_query", "streaming_search", "update_many", "update_one",
];

pub(super) fn is_library_name(name: &str) -> bool {
    LIBRARY_NAMES.contains(&name)
}

/// What the names of one module or body mean.
#[derive(Clone)]
pub(super) struct Scope {
    /// The directory that holds the crate root, which tells the modules of two crates apart, then the
    /// module below it.
    module: Vec<String>,
    /// The roots of the crates of the project, by the name that a path writes.
    crates: Rc<BTreeMap<String, String>>,
    /// The names that `use` brings in: a path like `module`, or none for a path out of the project.
    imports: HashMap<String, Option<Vec<String>>>,
    /// The modules declared in this module.
    modules: HashSet<String>,
    /// The names that the bodies around bind, which hide an imported function.
    bound: HashSet<String>,
    /// The free functions of the file, which the analysis follows by their names.
    functions: Rc<HashSet<String>>,
}

impl Scope {
    /// The scope of the file at `path`; none for a file that is no module of a crate under `src`.
    pub(super) fn of_file(path: &str, tree: &SyntaxNode, crates: &BTreeMap<String, String>) -> Option<Self> {
        let parts: Vec<&str> = path.split('/').collect();
        let at = parts.iter().rposition(|part| *part == SOURCES).filter(|at| at + 1 < parts.len())?;
        let directory = parts[..=at].join("/");
        let krate = RustCrate { name: String::new(), source_directory: directory.clone() };
        let mut module = vec![owner_of_directory(&directory)];
        module.extend(module_in(&krate, &parts[at + 1..].join("/"))?.segments);
        let mut functions = HashSet::new();
        free_functions(tree, &mut functions);
        let mut scope = Self { module, crates: Rc::new(crates.clone()), imports: HashMap::new(), modules: HashSet::new(), bound: HashSet::new(), functions: Rc::new(functions) };
        scope.read_items(tree);
        Some(scope)
    }

    /// The scope inside the inline module `node`.
    pub(super) fn inline(&self, node: &SyntaxNode) -> Self {
        let mut scope = Self { imports: HashMap::new(), modules: HashSet::new(), bound: HashSet::new(), ..self.clone() };
        scope.module.extend(child(node, "identifier").map(name));
        node.children.iter().for_each(|item| scope.read_items(item));
        scope
    }

    /// The scope inside a function or closure with these parameters and body.
    pub(super) fn body(&self, parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> Self {
        let mut scope = self.clone();
        parameters.into_iter().chain([body]).for_each(|node| bindings(node, &mut scope.bound));
        uses(body, &[FUNCTION, MODULE]).into_iter().for_each(|tree| scope.import(tree, &[]));
        scope
    }

    /// The owner of the free functions of this module.
    pub(super) fn owner(&self) -> String {
        self.module.join("/")
    }

    /// The owner and the name of the free function of the crate that the call of `callee` names.
    pub(super) fn called(&self, callee: &str) -> Option<(String, String)> {
        let mut segments: Vec<String> = callee.split("::").map(str::to_owned).collect();
        while segments.last().is_some_and(String::is_empty) {
            segments.pop();
        }
        let last = segments.pop()?;
        let path = if segments.is_empty() { self.imported(&last)? } else { self.in_module(&segments, last)? };
        let (function, module) = path.split_last()?;
        // A capitalized name is a tuple struct or a variant.
        (!function.starts_with(char::is_uppercase)).then(|| (module.join("/"), function.clone()))
    }

    /// The path of the function that a bare call of `called` names, when `use` brought it in.
    fn imported(&self, called: &str) -> Option<Vec<String>> {
        if self.bound.contains(called) || self.functions.contains(called) {
            return None;
        }
        self.imports.get(called)?.clone()
    }

    /// The path of the function `last` in the module that `segments` names; none for a type.
    fn in_module(&self, segments: &[String], last: String) -> Option<Vec<String>> {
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
            _ => match self.imports.get(first) {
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
        self.modules.extend(declared);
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
        if written.is_none() || tree.children.iter().any(|c| is_token(c, "'*'")) {
            return;
        }
        if segments.len() > 1 && segments.last().is_some_and(|last| last == "self") {
            segments.pop();
        }
        let alias = child(tree, "identifier").map(name).or_else(|| segments.last().cloned());
        if let Some(alias) = alias {
            let path = self.resolve(&segments);
            self.imports.insert(alias, path);
        }
    }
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

/// The names that patterns and nested functions bind at or below `node`.
fn bindings(node: &SyntaxNode, found: &mut HashSet<String>) {
    if matches!(node.kind.as_str(), "identifierPattern" | FUNCTION) {
        found.extend(child(node, "identifier").map(name));
    }
    node.children.iter().for_each(|c| bindings(c, found));
}
