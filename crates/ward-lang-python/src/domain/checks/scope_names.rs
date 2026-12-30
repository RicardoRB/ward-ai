//! What a name means at a place: the nearest scope that binds it, and the statements that do.
use super::helpers::{bare_name, binding_targets, defined_name, of_kinds};
use super::local_bindings::{BINDERS, Bound, bound_in, mentions, other_target, unpacks_into};
use super::private_imports::bound_names;
use super::bodies::own_scope;
use crate::domain::syntax::plain_name;
use crate::domain::flow::{Aliases, import_aliases};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The statements that bind or unbind a name besides those of [`BINDERS`].
const OTHER_BINDERS: [&str; 5] = ["del_stmt", "funcdef", "classdef", "import_name", "import_from"];

/// What one scope says about a name.
pub(super) struct Names<'t> {
    pub bound: Bound<'t>,
    pub functions: Vec<&'t SyntaxNode>,
    pub classes: Vec<&'t SyntaxNode>,
    pub imported: bool,
}

impl Names<'_> {
    fn only_imported(&self) -> bool {
        self.imported && !self.bound.binds() && self.functions.is_empty() && self.classes.is_empty()
    }

    fn binds(&self) -> bool {
        self.bound.binds() || self.imported || !(self.functions.is_empty() && self.classes.is_empty())
    }
}

/// The scopes whose names a place sees, the innermost first: its functions, then the file.
pub(super) fn scopes<'t>(root: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> Vec<&'t SyntaxNode> {
    let functions = ancestors.iter().rev().filter(|a| a.kind == "funcdef").copied();
    functions.chain(std::iter::once(root)).collect()
}

/// What a name means in one scope, or the statements that bind it there.
type PerName<T> = RefCell<HashMap<(usize, String), T>>;

/// The names and classes of one file. Each answer is worked out once: a check asks about the same
/// names many times, and each first answer walks a scope.
pub(super) struct FileNames<'t> {
    pub root: &'t SyntaxNode,
    names: PerName<Rc<Names<'t>>>,
    sites: PerName<Rc<[&'t SyntaxNode]>>,
    /// The ancestors of each class, by the class node.
    classes: OnceCell<HashMap<usize, Vec<&'t SyntaxNode>>>,
    aliases: OnceCell<Aliases>,
    lineages: RefCell<HashMap<usize, Rc<[&'t SyntaxNode]>>>,
}

fn key(node: &SyntaxNode) -> usize {
    std::ptr::from_ref(node).addr()
}

fn remembered<T: Clone>(known: &PerName<T>, scope: &SyntaxNode, name: &str, find: impl FnOnce() -> T) -> T {
    let at = (key(scope), name.to_owned());
    if let Some(found) = known.borrow().get(&at) {
        return found.clone();
    }
    let found = find();
    known.borrow_mut().insert(at, found.clone());
    found
}

impl<'t> FileNames<'t> {
    pub(super) fn new(root: &'t SyntaxNode) -> Self {
        Self {
            root,
            names: RefCell::default(),
            sites: RefCell::default(),
            classes: OnceCell::new(),
            aliases: OnceCell::new(),
            lineages: RefCell::default(),
        }
    }

    /// The nearest scope that binds `name`, with what it says about it.
    pub(super) fn lookup(&self, ancestors: &[&'t SyntaxNode], name: &str) -> Option<(&'t SyntaxNode, Rc<Names<'t>>)> {
        scopes(self.root, ancestors)
            .into_iter()
            .map(|scope| (scope, remembered(&self.names, scope, name, || Rc::new(names_in(scope, name)))))
            .find(|(_, names)| names.binds())
    }

    /// The dotted name that `written` means through an import that binds its first part in the
    /// nearest scope; `None` for a name that the file defines itself or never binds.
    pub(super) fn imported_as(&self, ancestors: &[&'t SyntaxNode], written: &str) -> Option<String> {
        let (head, rest) = written.split_once('.').map_or((written, ""), |(head, rest)| (head, rest));
        let (_, names) = self.lookup(ancestors, head)?;
        if !names.only_imported() {
            return None;
        }
        let aliases = self.aliases.get_or_init(|| import_aliases(self.root, None));
        let target = aliases.get(head).map_or(head, String::as_str);
        Some(if rest.is_empty() { target.to_owned() } else { format!("{target}.{rest}") })
    }

    /// The statements of the scope that bind, rebind or delete `name`.
    pub(super) fn sites(&self, scope: &'t SyntaxNode, name: &str) -> Rc<[&'t SyntaxNode]> {
        remembered(&self.sites, scope, name, || sites(scope, name).into())
    }

    /// The class of the file that `name` means at a place, the last definition when there are several.
    pub(super) fn class_named(&self, ancestors: &[&'t SyntaxNode], name: &str) -> Option<&'t SyntaxNode> {
        self.lookup(ancestors, name).and_then(|(_, names)| names.classes.last().copied())
    }

    /// The nodes above a class of the file, root first.
    pub(super) fn ancestors_of(&self, class: &SyntaxNode) -> &[&'t SyntaxNode] {
        let classes = self.classes.get_or_init(|| {
            of_kinds(self.root, &["classdef"]).into_iter().map(|visit| (key(visit.node), visit.ancestors)).collect()
        });
        classes.get(&key(class)).map_or(&[][..], Vec::as_slice)
    }

    /// A class of the file and, after it, the classes of the file that it derives from.
    pub(super) fn lineage(&self, class: &'t SyntaxNode) -> Rc<[&'t SyntaxNode]> {
        if let Some(found) = self.lineages.borrow().get(&key(class)) {
            return Rc::clone(found);
        }
        let mut found = vec![class];
        let mut at = 0;
        while at < found.len() {
            let current = found[at];
            let above = self.ancestors_of(current);
            for base in base_names(current) {
                if let Some(parent) = self.class_named(above, &base)
                    && !found.iter().any(|known| std::ptr::eq(*known, parent))
                {
                    found.push(parent);
                }
            }
            at += 1;
        }
        let found: Rc<[&'t SyntaxNode]> = found.into();
        self.lineages.borrow_mut().insert(key(class), Rc::clone(&found));
        found
    }
}

fn names_in<'t>(scope: &'t SyntaxNode, name: &str) -> Names<'t> {
    let definitions = |kind: &str| -> Vec<&'t SyntaxNode> {
        own_scope(scope, &[kind]).into_iter().filter(|d| defined_name(d).as_deref() == Some(name)).collect()
    };
    let imports = own_scope(scope, &["import_name", "import_from"]);
    Names {
        bound: bound_in(scope, name),
        functions: definitions("funcdef"),
        classes: definitions("classdef"),
        imported: imports.iter().any(|import| bound_names(import).iter().any(|bound| bound == name)),
    }
}

/// The statements of the scope that bind, rebind or delete `name`.
pub(super) fn sites<'t>(scope: &'t SyntaxNode, name: &str) -> Vec<&'t SyntaxNode> {
    let kinds: Vec<&str> = BINDERS.iter().chain(OTHER_BINDERS.iter()).copied().collect();
    own_scope(scope, &kinds).into_iter().filter(|node| binds(node, name)).collect()
}

fn binds(node: &SyntaxNode, name: &str) -> bool {
    match node.kind.as_str() {
        "expr_stmt" => assigns(node, name),
        "tfpdef" => node.children.first().is_some_and(|first| text(first) == name),
        "del_stmt" => deleted_names(node).iter().any(|deleted| deleted == name),
        "funcdef" | "classdef" => defined_name(node).as_deref() == Some(name),
        "import_name" | "import_from" => bound_names(node).iter().any(|bound| bound == name),
        _ => other_target(node).is_some_and(|target| mentions(target, name)),
    }
}

fn assigns(statement: &SyntaxNode, name: &str) -> bool {
    let augmented = statement.children.iter().any(|part| part.kind == "augassign");
    let targets = binding_targets(statement);
    targets.into_iter().any(|target| bare_name(target).as_deref() == Some(name) || unpacks_into(target, name))
        || (augmented && statement.children.first().and_then(bare_name).as_deref() == Some(name))
}

/// The bare names of a `del` statement: `del cache[key]` and `del box.value` unbind no name.
pub(super) fn deleted_names(statement: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    statement.children.iter().skip(1).for_each(|target| bare_targets(target, &mut found));
    found
}

fn bare_targets(node: &SyntaxNode, found: &mut Vec<String>) {
    if let Some(name) = plain_name(node) {
        found.push(text(name));
    } else if matches!(node.kind.as_str(), "exprlist" | "testlist_comp" | "atom" | "expr" | "star_expr") {
        node.children.iter().for_each(|child| bare_targets(child, found));
    }
}

/// The bases of a class as written, keywords such as `metaclass=` left out.
pub(super) fn base_names(class: &SyntaxNode) -> Vec<String> {
    let parts = &class.children;
    let Some(open) = parts.iter().position(|part| text(part) == "(") else {
        return Vec::new();
    };
    let Some(inside) = parts.get(open + 1).filter(|part| text(part) != ")") else {
        return Vec::new();
    };
    let listed = if inside.kind == "arglist" { inside.children.iter().collect() } else { vec![inside] };
    listed.into_iter().map(text).filter(|base| base != "," && !base.contains('=')).collect()
}
