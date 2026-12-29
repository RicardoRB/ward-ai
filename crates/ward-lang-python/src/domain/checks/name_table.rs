//! Every binding a file makes of every name, by the scope that owns it, so that a check can ask what
//! a name stands for at a place as Python resolves it: a function reads its own bindings, then those
//! of the functions around it and of the module, and never those of a class around it.
use super::bodies::own_scope;
use super::helpers::{binding_targets, binding_value, unwrap_any};
use crate::domain::flow::{import_aliases, resolve_import};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The statements that run the definitions below them only sometimes, or more than once.
const BRANCHES: [&str; 6] = ["if_stmt", "for_stmt", "while_stmt", "try_stmt", "with_stmt", "match_stmt"];
const MODULE: usize = 0;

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
struct Scope<'t> {
    parent: Option<usize>,
    is_class: bool,
    names: HashMap<String, Vec<Bind<'t>>>,
    /// The `self.name` bindings that the methods of a class make.
    attributes: HashMap<String, Vec<Bind<'t>>>,
    globals: BTreeSet<String>,
    nonlocals: BTreeSet<String>,
}

/// The bindings of a file.
pub(super) struct NameTable<'t> {
    scopes: Vec<Scope<'t>>,
    by_start: HashMap<usize, usize>,
    /// The file has a `from module import *`, so a name it never binds may not be the built-in one.
    star: bool,
}

#[derive(Clone, Copy)]
struct Context {
    scope: usize,
    branched: bool,
}

impl<'t> NameTable<'t> {
    pub(super) fn of(root: &'t SyntaxNode) -> Self {
        let mut table = Self {
            scopes: vec![Scope::default()],
            by_start: HashMap::new(),
            star: false,
        };
        table.walk(root, Context { scope: MODULE, branched: false });
        table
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

    fn class_around(&self, scope: usize) -> Option<usize> {
        let mut next = Some(scope);
        while let Some(current) = next {
            if self.scopes[current].is_class {
                return Some(current);
            }
            next = self.scopes[current].parent;
        }
        None
    }

    fn walk(&mut self, node: &'t SyntaxNode, context: Context) {
        match node.kind.as_str() {
            "funcdef" => return self.function(node, context),
            "classdef" => return self.class(node, context),
            "lambdef" => return,
            "expr_stmt" => self.assignment(node, context.scope),
            "for_stmt" => self.other_at(node, 1, context.scope),
            "with_item" => self.other_at(node, 2, context.scope),
            "except_clause" => self.other_at(node, 3, context.scope),
            "pattern_capture_target" => self.other_at(node, 0, context.scope),
            "namedexpr_test" => self.walrus(node, context.scope),
            "del_stmt" => self.deletion(node, context.scope),
            "import_name" | "import_from" => self.import(node, context.scope),
            _ => {}
        }
        let branched = context.branched || BRANCHES.contains(&node.kind.as_str());
        for child in &node.children {
            self.walk(child, Context { branched, ..context });
        }
    }

    fn open(&mut self, node: &SyntaxNode, parent: usize, is_class: bool) -> usize {
        let id = self.scopes.len();
        self.scopes.push(Scope { parent: Some(parent), is_class, ..Scope::default() });
        self.by_start.insert(node.span.start_offset(), id);
        id
    }

    fn function(&mut self, node: &'t SyntaxNode, context: Context) {
        if let Some(name) = node.children.get(1) {
            self.bind(context.scope, &text(name), Bind::Other);
        }
        let scope = self.open(node, context.scope, false);
        for statement in own_scope(node, &["global_stmt", "nonlocal_stmt"]) {
            let names = statement.children.iter().filter(|c| c.kind == "name").map(text);
            if statement.kind == "global_stmt" {
                self.scopes[scope].globals.extend(names);
            } else {
                self.scopes[scope].nonlocals.extend(names);
            }
        }
        for child in &node.children {
            if child.kind == "parameters" {
                self.parameters(child, scope);
            } else {
                self.walk(child, Context { scope, branched: false });
            }
        }
    }

    /// Parameters bind in the function; those after a star hold a tuple or a dictionary.
    fn parameters(&mut self, node: &'t SyntaxNode, scope: usize) {
        for list in &node.children {
            let items = if list.kind == "typedargslist" { list.children.as_slice() } else { std::slice::from_ref(list) };
            let mut starred = false;
            for item in items {
                if item.kind == "tfpdef" {
                    let bind = match item.children.get(2) {
                        Some(annotation) if !starred => Bind::Annotation(annotation),
                        _ => Bind::Other,
                    };
                    if let Some(name) = item.children.first() {
                        self.bind(scope, &text(name), bind);
                    }
                }
                starred = matches!(text(item).as_str(), "*" | "**");
            }
        }
    }

    fn class(&mut self, node: &'t SyntaxNode, context: Context) {
        if let Some(name) = node.children.get(1) {
            let class = Bind::Class { node, direct: !context.branched };
            self.bind(context.scope, &text(name), class);
        }
        let scope = self.open(node, context.scope, true);
        for child in &node.children {
            self.walk(child, Context { scope, branched: false });
        }
    }

    fn bind(&mut self, scope: usize, name: &str, bind: Bind<'t>) {
        if self.scopes[scope].globals.contains(name) {
            self.push(MODULE, name, bind);
        } else if self.scopes[scope].nonlocals.contains(name) {
            // The owner is one of the functions around; telling each of them only loses proofs.
            let mut next = self.scopes[scope].parent;
            while let Some(current) = next.filter(|at| *at != MODULE) {
                self.push(current, name, bind);
                next = self.scopes[current].parent;
            }
        } else {
            self.push(scope, name, bind);
        }
    }

    fn push(&mut self, scope: usize, name: &str, bind: Bind<'t>) {
        self.scopes[scope].names.entry(name.to_owned()).or_default().push(bind);
    }

    /// Binds what a target names: a name, a `self.name`, or each of the parts of an unpacking.
    fn target(&mut self, node: &'t SyntaxNode, scope: usize, bind: Bind<'t>) {
        let inner = unwrap_any(node);
        if inner.kind == "NAME" {
            self.bind(scope, &text(inner), bind);
        } else if let Some(name) = self_attribute(inner) {
            if let Some(class) = self.class_around(scope).filter(|class| *class != scope) {
                self.scopes[class].attributes.entry(name).or_default().push(bind);
            }
        } else if inner.kind != "atom_expr" {
            for child in &inner.children {
                self.target(child, scope, Bind::Other);
            }
        }
    }

    fn other_at(&mut self, node: &'t SyntaxNode, at: usize, scope: usize) {
        if let Some(target) = node.children.get(at) {
            self.target(target, scope, Bind::Other);
        }
    }

    fn assignment(&mut self, statement: &'t SyntaxNode, scope: usize) {
        let parts = &statement.children;
        let annotation = parts.get(1).filter(|p| p.kind == "annassign").and_then(|p| p.children.get(1));
        if let Some(annotation) = annotation {
            self.target(&parts[0], scope, Bind::Annotation(annotation));
        } else if parts.get(1).is_some_and(|p| p.kind == "augassign") {
            self.target(&parts[0], scope, Bind::Kept);
        } else {
            for target in binding_targets(statement) {
                let value = binding_value(statement);
                self.target(target, scope, Bind::Value { value, scope });
            }
        }
    }

    fn walrus(&mut self, node: &'t SyntaxNode, scope: usize) {
        if let [target, operator, value] = node.children.as_slice()
            && text(operator) == ":="
        {
            self.target(target, scope, Bind::Value { value, scope });
        }
    }

    fn deletion(&mut self, node: &'t SyntaxNode, scope: usize) {
        for child in node.children.iter().skip(1) {
            let targets = if child.kind == "exprlist" { child.children.iter().collect() } else { vec![child] };
            for target in targets {
                let inner = unwrap_any(target);
                if inner.kind == "NAME" {
                    self.bind(scope, &text(inner), Bind::Kept);
                }
            }
        }
    }

    fn import(&mut self, statement: &'t SyntaxNode, scope: usize) {
        if statement.children.iter().any(|c| text(c) == "*") {
            self.star = true;
        }
        for alias in super::helpers::of_kinds(statement, &["dotted_as_name", "import_as_name"]) {
            let parts = &alias.node.children;
            let renamed = parts.iter().rev().find(|c| c.kind == "name");
            let module = parts.iter().find(|c| c.kind == "dotted_name").and_then(|d| d.children.first());
            if let Some(name) = renamed.or(module) {
                self.bind(scope, &text(name), Bind::Import(statement));
            }
        }
    }
}

/// The name in `self.name`, when the node is exactly that.
pub(super) fn self_attribute(node: &SyntaxNode) -> Option<String> {
    let [receiver, trailer] = node.children.as_slice() else {
        return None;
    };
    let [dot, name] = trailer.children.as_slice() else {
        return None;
    };
    (node.kind == "atom_expr" && text(receiver) == "self" && text(dot) == ".").then(|| text(name))
}
