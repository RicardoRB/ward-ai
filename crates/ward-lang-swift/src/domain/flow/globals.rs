//! The functions a Swift project declares at file level, so that the taint analysis can follow a
//! bare call of one into another file. A call gets [`OWNER`] as its receiver only when it cannot
//! mean something nearer: a name that the function around it binds, or, inside a type, a name that a
//! type of the project has as a method or property (a member wins over a global, also when another
//! file declares it in an extension). A `private` or `fileprivate` function is out of reach of other
//! files and stays as it is, as does a function that no other file calls bare: so that a new
//! function changes what the other files lower to only when one of them calls it.

use super::syntax::{child, text};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The owner of the free functions, which no type can be named.
pub(super) const OWNER: &str = "$module";

const FUNCTION: &str = "function_declaration";
const NAME: &str = "function_name";
const TYPES: [&str; 6] = ["class_declaration", "struct_declaration", "enum_declaration", "protocol_declaration", "extension_declaration", "actor_declaration"];
const BINDINGS: [&str; 6] = [NAME, "identifier_pattern", "local_parameter_name", "external_parameter_name", "closure_parameter_name", "closure_parameter_clause_identifier_list"];

/// The names of the functions of a file or a project.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FunctionNames {
    /// The functions at file level that other files can call.
    pub globals: BTreeSet<String>,
    /// The methods and properties of types.
    pub members: BTreeSet<String>,
    /// The lower-case names called bare that the function around the call does not bind.
    pub calls: BTreeSet<String>,
}

impl FunctionNames {
    /// The names that the file with this tree declares.
    #[must_use]
    pub fn of_file(tree: &SyntaxNode) -> Self {
        let mut found = Self::default();
        found.collect(tree, false);
        calls(tree, &BTreeSet::new(), &mut found.calls);
        found
    }

    /// The names of the files of a project: the functions at file level that a file other than the
    /// declaring one calls, and the members that can hide one of them, which is all that changes what
    /// a call means.
    #[must_use]
    pub fn of_files(files: impl IntoIterator<Item = Self>) -> Self {
        let files: Vec<Self> = files.into_iter().collect();
        let mut declared: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (file, found) in files.iter().enumerate() {
            found.globals.iter().for_each(|name| declared.entry(name).or_default().push(file));
        }
        let mut all = Self::default();
        for (file, found) in files.iter().enumerate() {
            for name in &found.calls {
                if declared.get(name.as_str()).is_some_and(|at| at.iter().any(|at| *at != file)) {
                    all.globals.insert(name.clone());
                }
            }
        }
        all.members = files.iter().flat_map(|found| &found.members).filter(|member| all.globals.contains(*member)).cloned().collect();
        all
    }

    fn collect(&mut self, node: &SyntaxNode, in_type: bool) {
        match node.kind.as_str() {
            FUNCTION => return self.function(node, in_type),
            "variable_declaration" | "constant_declaration" if in_type => bindings(node, &mut self.members),
            _ => {}
        }
        let in_type = in_type || TYPES.contains(&node.kind.as_str());
        node.children.iter().for_each(|c| self.collect(c, in_type));
    }

    fn function(&mut self, node: &SyntaxNode, in_type: bool) {
        let Some(name) = child(node, NAME).map(text) else {
            return;
        };
        if in_type {
            self.members.insert(name);
        } else if is_visible(node) {
            self.globals.insert(name);
        }
    }

    /// What the names add to the lowering of a file, empty for a project without free functions.
    pub(super) fn digest(&self) -> String {
        let list = |names: &BTreeSet<String>| names.iter().map(String::as_str).collect::<Vec<_>>().join(",");
        if self.globals.is_empty() { String::new() } else { format!("{};{}", list(&self.globals), list(&self.members)) }
    }
}

/// The names that a bare call at or below `node` writes, apart from those in `bound`.
fn calls(node: &SyntaxNode, bound: &BTreeSet<String>, found: &mut BTreeSet<String>) {
    if node.kind == FUNCTION || node.kind == "initializer_declaration" {
        let mut inner = bound.clone();
        node.children.iter().filter(|c| c.kind != NAME).for_each(|c| bindings(c, &mut inner));
        return node.children.iter().for_each(|c| calls(c, &inner, found));
    }
    if let Some(name) = called(node).filter(|name| name.starts_with(|c: char| c.is_lowercase() || c == '_') && !bound.contains(name)) {
        found.insert(name);
    }
    node.children.iter().for_each(|c| calls(c, bound, found));
}

/// The name of the bare call that `node` is: `name(..)` or `name { .. }`.
fn called(node: &SyntaxNode) -> Option<String> {
    let [callee, arguments] = node.children.as_slice() else {
        return None;
    };
    let call = matches!(arguments.kind.as_str(), "function_call_argument_clause" | "trailing_closure");
    let plain = callee.children.first().filter(|first| callee.children.len() == 1 && first.kind == "primary_expression");
    plain.filter(|_| call && node.kind == "postfix_expression").map(text)
}

/// Whether other files can call the function `node`.
pub(super) fn is_visible(node: &SyntaxNode) -> bool {
    child(node, "function_head").is_none_or(|head| !text(head).contains("private"))
}

/// The names that patterns, parameters and functions bind at or below `node`.
fn bindings(node: &SyntaxNode, found: &mut BTreeSet<String>) {
    if BINDINGS.contains(&node.kind.as_str()) {
        node.children.iter().for_each(|c| {
            found.insert(text(c));
        });
    }
    node.children.iter().for_each(|c| bindings(c, found));
}

/// What a bare call in one function or initializer can mean.
#[derive(Clone, Default)]
pub(super) struct Callable {
    names: Arc<FunctionNames>,
    /// Shared by the nodes of one function and copied only where a function binds more names.
    bound: Arc<HashSet<String>>,
    in_type: bool,
    project: bool,
}

impl Callable {
    pub(super) fn new(names: Arc<FunctionNames>, project: bool) -> Self {
        Self { names, project, ..Self::default() }
    }

    /// Whether the project is known, so a call says where it may declare what it calls.
    pub(super) const fn knows_project(&self) -> bool {
        self.project
    }

    /// Inside the type that `node` declares, or `self` when it declares none.
    pub(super) fn entering(&self, node: &SyntaxNode) -> Self {
        Self { in_type: self.in_type || TYPES.contains(&node.kind.as_str()), ..self.clone() }
    }

    /// Inside the function `node`, whose names hide globals.
    pub(super) fn binding(&self, node: &SyntaxNode) -> Self {
        let mut found = BTreeSet::new();
        node.children.iter().filter(|c| c.kind != NAME).for_each(|c| bindings(c, &mut found));
        let mut inner = self.clone();
        if !found.is_empty() {
            Arc::make_mut(&mut inner.bound).extend(found);
        }
        inner
    }

    /// Whether the project declares `name` as a function at file level.
    pub(super) fn declares(&self, name: &str) -> bool {
        self.names.globals.contains(name)
    }

    /// Whether a bare call of `name` can only mean a free function of the project.
    pub(super) fn is_global(&self, name: &str) -> bool {
        self.names.globals.contains(name) && !self.bound.contains(name) && !(self.in_type && self.names.members.contains(name))
    }
}
