//! What each way of binding a name adds to the `NameTable` being built, in the scope that owns the
//! name.
use super::helpers::{binding_targets, binding_value, of_kinds, unwrap_any};
use super::name_table::{Bind, MODULE, NameTable, self_attribute};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// Adds bindings to the table it owns.
pub(super) struct Binder<'t> {
    pub(super) table: NameTable<'t>,
}

impl<'t> Binder<'t> {
    pub(super) fn new() -> Self {
        Self { table: NameTable::empty() }
    }

    pub(super) fn finish(self) -> NameTable<'t> {
        self.table
    }

    pub(super) fn bind(&mut self, scope: usize, name: &str, bind: Bind<'t>) {
        if self.table.scopes[scope].globals.contains(name) {
            self.push(MODULE, name, bind);
        } else if self.table.scopes[scope].nonlocals.contains(name) {
            // The owner is one of the functions around; telling each of them only loses proofs.
            let mut next = self.table.scopes[scope].parent;
            while let Some(current) = next.filter(|at| *at != MODULE) {
                self.push(current, name, bind);
                next = self.table.scopes[current].parent;
            }
        } else {
            self.push(scope, name, bind);
        }
    }

    fn push(&mut self, scope: usize, name: &str, bind: Bind<'t>) {
        self.table.scopes[scope].names.entry(name.to_owned()).or_default().push(bind);
    }

    /// Binds what a target names: a name, a `self.name`, or each of the parts of an unpacking.
    fn target(&mut self, node: &'t SyntaxNode, scope: usize, bind: Bind<'t>) {
        let inner = unwrap_any(node);
        if inner.kind == "NAME" {
            self.bind(scope, &text(inner), bind);
        } else if let Some(name) = self_attribute(inner) {
            if let Some(class) = self.table.class_around(scope).filter(|class| *class != scope) {
                self.table.scopes[class].attributes.entry(name).or_default().push(bind);
            }
        } else if inner.kind != "atom_expr" {
            for child in &inner.children {
                self.target(child, scope, Bind::Other);
            }
        }
    }

    pub(super) fn other_at(&mut self, node: &'t SyntaxNode, at: usize, scope: usize) {
        if let Some(target) = node.children.get(at) {
            self.target(target, scope, Bind::Other);
        }
    }

    pub(super) fn assignment(&mut self, statement: &'t SyntaxNode, scope: usize) {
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

    pub(super) fn walrus(&mut self, node: &'t SyntaxNode, scope: usize) {
        if let [target, operator, value] = node.children.as_slice()
            && text(operator) == ":="
        {
            self.target(target, scope, Bind::Value { value, scope });
        }
    }

    pub(super) fn deletion(&mut self, node: &'t SyntaxNode, scope: usize) {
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

    pub(super) fn import(&mut self, statement: &'t SyntaxNode, scope: usize) {
        if statement.children.iter().any(|c| text(c) == "*") {
            self.table.star = true;
        }
        for alias in of_kinds(statement, &["dotted_as_name", "import_as_name"]) {
            let parts = &alias.node.children;
            let renamed = parts.iter().rev().find(|c| c.kind == "name");
            let module = parts.iter().find(|c| c.kind == "dotted_name").and_then(|d| d.children.first());
            if let Some(name) = renamed.or(module) {
                self.bind(scope, &text(name), Bind::Import(statement));
            }
        }
    }
}
