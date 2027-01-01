//! Every binding a file makes of every name, by the scope that owns it, so that a check can ask what
//! a name stands for at a place as Python resolves it: a function reads its own bindings, then those
//! of the functions around it and of the module, and never those of a class around it.
use super::name_table_builder::build;
use crate::domain::flow::{import_aliases, resolve_import};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

pub(super) const MODULE: usize = 0;

/// One way the file binds a name.
#[derive(Clone, Copy)]
pub(super) enum Bind<'t> {
    /// `name = value`, the value read in the scope that writes it.
    Value { value: &'t SyntaxNode, scope: usize },
    /// `name: annotation`, or an annotated parameter.
    Annotation(&'t SyntaxNode),
    /// A `class` statement, `direct` when it is a statement of its scope in no branch or loop.
    Class { node: &'t SyntaxNode, direct: bool },
    /// An import, by its statement.
    Import(&'t SyntaxNode),
    /// An augmented assignment or a `del`: it cannot turn one built-in collection into another.
    Kept,
    /// Any other way, such as a loop target or an unpacking.
    Other,
}

#[derive(Default)]
pub(super) struct Scope<'t> {
    pub(super) parent: Option<usize>,
    pub(super) is_class: bool,
    pub(super) names: HashMap<String, Vec<Bind<'t>>>,
    /// The `self.name` bindings that the methods of a class make.
    pub(super) attributes: HashMap<String, Vec<Bind<'t>>>,
    pub(super) globals: BTreeSet<String>,
    pub(super) nonlocals: BTreeSet<String>,
}

/// The bindings of a file.
pub(super) struct NameTable<'t> {
    pub(super) scopes: Vec<Scope<'t>>,
    pub(super) by_start: HashMap<usize, usize>,
    /// The file has a `from module import *`, so a name it never binds may not be the built-in one.
    pub(super) star: bool,
}

impl<'t> NameTable<'t> {
    pub(super) fn of(root: &'t SyntaxNode) -> Self {
        build(root)
    }

    /// The table with the module scope alone, as the walk of a file starts.
    pub(super) fn empty() -> Self {
        Self {
            scopes: vec![Scope::default()],
            by_start: HashMap::new(),
            star: false,
        }
    }

    /// The scope in which a node with these ancestors is written.
    pub(super) fn scope_at(&self, ancestors: &[&SyntaxNode]) -> usize {
        ancestors
            .iter()
            .rev()
            .filter(|a| matches!(a.kind.as_str(), "funcdef" | "classdef"))
            .find_map(|a| self.by_start.get(&a.span.start_offset()).copied())
            .unwrap_or(MODULE)
    }

    /// The bindings `name` has where `scope` reads it; `None` when the file never binds it there.
    pub(super) fn lookup(&self, scope: usize, name: &str) -> Option<&[Bind<'t>]> {
        let mut next = Some(scope);
        while let Some(current) = next {
            let found = &self.scopes[current];
            // A class body is not a scope that its methods read.
            if (current == scope || !found.is_class)
                && let Some(binds) = found.names.get(name)
            {
                return Some(binds);
            }
            next = found.parent;
        }
        None
    }

    /// The bindings of `self.name` in the class around `scope`, with those of its body.
    pub(super) fn attribute(&self, scope: usize, name: &str) -> Vec<Bind<'t>> {
        let Some(class) = self.class_around(scope) else {
            return Vec::new();
        };
        let class = &self.scopes[class];
        let held = |map: &HashMap<String, Vec<Bind<'t>>>| map.get(name).cloned().unwrap_or_default();
        [held(&class.attributes), held(&class.names)].concat()
    }

    /// Whether `name`, read in `scope`, is the built-in of that name.
    pub(super) fn is_builtin(&self, scope: usize, name: &str) -> bool {
        !self.star && self.lookup(scope, name).is_none()
    }

    /// The dotted names that the imports binding the head of a dotted name, where `scope` reads it,
    /// give it, one for each of them; `None` when a binding is not an import or names no target.
    pub(super) fn imported(&self, scope: usize, dotted: &str) -> Option<Vec<String>> {
        let head = dotted.split('.').next().unwrap_or(dotted);
        self.lookup(scope, head)?
            .iter()
            .map(|bind| match bind {
                Bind::Import(statement) => resolve_import(dotted, &import_aliases(statement, None)),
                _ => None,
            })
            .collect()
    }

    /// Whether only imports bind a dotted name read in `scope`, each as one of `targets`.
    pub(super) fn imported_as_one_of(&self, scope: usize, dotted: &str, targets: &[&str]) -> bool {
        self.imported(scope, dotted).is_some_and(|found| found.iter().all(|full| targets.contains(&full.as_str())))
    }

    pub(super) fn class_around(&self, scope: usize) -> Option<usize> {
        let mut next = Some(scope);
        while let Some(current) = next {
            if self.scopes[current].is_class {
                return Some(current);
            }
            next = self.scopes[current].parent;
        }
        None
    }
}

/// The name in `self.name`, when the node is exactly that.
pub(super) fn self_attribute(node: &SyntaxNode) -> Option<String> {
    attribute_of(node, "self")
}

/// The name in `owner.name`, when the node is exactly that.
pub(super) fn attribute_of(node: &SyntaxNode, owner: &str) -> Option<String> {
    let [receiver, trailer] = node.children.as_slice() else {
        return None;
    };
    let [dot, name] = trailer.children.as_slice() else {
        return None;
    };
    (node.kind == "atom_expr" && text(receiver) == owner && text(dot) == ".").then(|| text(name))
}
