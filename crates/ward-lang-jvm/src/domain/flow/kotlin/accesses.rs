//! The variable accesses of a Kotlin body, read from the resolved names of the file: the locals
//! of the body, outside the bodies nested in it, and the implicit reads of an extension receiver.

use crate::domain::tree_shapes::BINARY_PARTS;
use super::syntax::{children, contains, parts, text};
use super::view::View;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses};
use ward_analysis_api::domain::scope::{BindingKind, NameReference, ReferenceAccess, UnitScopes};

const LOCAL: [BindingKind; 3] = [BindingKind::Variable, BindingKind::Constant, BindingKind::Parameter];

/// The accesses of the nodes of one body.
pub(super) struct Accesses {
    scopes: Arc<UnitScopes>,
    body: Span,
    nested: Vec<Span>,
    write_ends: Rc<HashMap<usize, usize>>,
    implicit: Vec<VariableAccess>,
    view: Rc<RefCell<View>>,
}

impl Accesses {
    /// The accesses of the body at `body`, without those of the bodies at `nested`.
    pub(super) fn new(
        scopes: Arc<UnitScopes>,
        body: Span,
        nested: Vec<Span>,
        hints: (Rc<HashMap<usize, usize>>, Vec<VariableAccess>),
        view: Rc<RefCell<View>>,
    ) -> Self {
        Self {
            scopes,
            body,
            nested,
            write_ends: hints.0,
            implicit: hints.1,
            view,
        }
    }

    /// A write and a read of the local `name` declared within `within`, at `at`.
    pub(super) fn clean(&self, name: &str, within: Span, at: Span) -> Vec<VariableAccess> {
        let declaration = self
            .scopes
            .references()
            .iter()
            .filter(|reference| reference.name == name)
            .filter(|reference| contains(within, reference.span) && self.is_local(reference))
            .find_map(|reference| reference.resolved.as_ref().map(|binding| binding.declaration));
        let Some(declaration) = declaration else {
            return Vec::new();
        };
        [AccessKind::Write, AccessKind::Read]
            .into_iter()
            .map(|kind| VariableAccess {
                name: name.into(),
                kind,
                span: at,
                declaration,
            })
            .collect()
    }

    /// Whether the variable of `access` is assigned besides its declaration.
    pub(super) fn reassigned(&self, access: &VariableAccess) -> bool {
        self.writes_of(access).next().is_some()
    }

    /// Where the variable of `access` is assigned besides its declaration.
    fn writes_of<'a>(&'a self, access: &'a VariableAccess) -> impl Iterator<Item = Span> + 'a {
        self.scopes
            .references()
            .iter()
            .filter(|reference| {
                reference.access == ReferenceAccess::Write
                    && reference.span != access.declaration
                    && reference.resolved.as_ref().is_some_and(|binding| binding.declaration == access.declaration)
            })
            .map(|reference| reference.span)
    }

    /// Whether the variable of `access` is assigned after `lambda` starts, or inside one of the
    /// `loops` around the lambda.
    pub(super) fn assigned_later(&self, access: &VariableAccess, lambda: Span, loops: &[Span]) -> bool {
        self.writes_of(access).any(|write| {
            write.start_offset() > lambda.start_offset()
                || loops.iter().any(|outer| contains(*outer, lambda) && contains(*outer, write))
        })
    }

    fn keyed(&self, reference: &NameReference) -> Option<(usize, VariableAccess)> {
        let binding = reference.resolved.as_ref()?;
        let write = reference.access == ReferenceAccess::Write;
        let access = VariableAccess {
            name: reference.name.clone().into(),
            kind: if write { AccessKind::Write } else { AccessKind::Read },
            span: reference.span,
            declaration: binding.declaration,
        };
        let start = reference.span.start_offset();
        let key = if write {
            self.write_ends
                .get(&start)
                .copied()
                .unwrap_or_else(|| reference.span.end_offset())
        } else {
            start
        };
        Some((key, access))
    }

    fn is_local(&self, reference: &NameReference) -> bool {
        let Some(binding) = reference.resolved.as_ref() else {
            return false;
        };
        reference.access != ReferenceAccess::Delete
            && LOCAL.contains(&binding.kind)
            && contains(self.body, binding.declaration)
            && !self.nested.iter().any(|inner| contains(*inner, reference.span))
    }
}

impl VariableAccesses for Accesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let span = node.span;
        let references = self.scopes.references();
        let first = references.partition_point(|r| r.span.start_offset() < span.start_offset());
        let mut found: Vec<(usize, VariableAccess)> = references[first..]
            .iter()
            .take_while(|r| r.span.start_offset() < span.end_offset())
            .filter(|r| r.span.end_offset() <= span.end_offset() && self.is_local(r))
            .filter_map(|r| self.keyed(r))
            .collect();
        found.extend(
            self.implicit
                .iter()
                .filter(|read| contains(span, read.span))
                .map(|read| (read.span.start_offset(), read.clone())),
        );
        found.sort_by_key(|(key, _)| *key);
        let view = self.view.borrow();
        found
            .into_iter()
            .map(|(_, access)| access)
            .filter(|access| view.shows_access(access))
            .collect()
    }
}

/// The accesses of a shared body, for the builder.
pub(super) struct SharedAccesses(pub(super) Rc<Accesses>);

impl VariableAccesses for SharedAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        self.0.of(node)
    }
}

/// The parameters declared within `parameters`.
pub(super) fn parameters(scopes: &UnitScopes, parameters: Span) -> Vec<VariableAccess> {
    scopes
        .bindings()
        .into_iter()
        .filter(|binding| binding.kind == BindingKind::Parameter && contains(parameters, binding.declaration))
        .map(|binding| VariableAccess {
            name: binding.name.clone().into(),
            kind: AccessKind::Parameter,
            span: binding.declaration,
            declaration: binding.declaration,
        })
        .collect()
}

/// The write of a catch clause's parameter.
pub(super) fn catch_parameter(name: &SyntaxNode) -> VariableAccess {
    VariableAccess {
        name: text(name).into(),
        kind: AccessKind::Write,
        span: name.span,
        declaration: name.span,
    }
}

/// The end of the statement that writes each name, by the name's start offset: a write takes
/// effect after the value it stores is read.
pub(super) fn write_ends(node: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    match node.kind.as_str() {
        "propertyDeclaration" => declared(node, node.span.end_offset(), ends),
        "forExpression" => {
            if let Some(iterable) = super::syntax::child(node, "expression") {
                declared(node, iterable.span.end_offset(), ends);
            }
        }
        "expression" => {
            let inner = parts(node);
            if inner.len() == BINARY_PARTS && inner[1].kind == "assignmentOperator" {
                target(inner[0], node, ends);
            }
        }
        "postfixUnaryExpression" => update(node, 0, ends),
        "prefixUnaryExpression" => update(node, 1, ends),
        _ => {}
    }
    node.children.iter().for_each(|child| write_ends(child, ends));
}

fn update(node: &SyntaxNode, name_index: usize, ends: &mut HashMap<usize, usize>) {
    let inner = parts(node);
    if inner.len() == 2 {
        target(inner[name_index], node, ends);
    }
}

fn target(expression: &SyntaxNode, statement: &SyntaxNode, ends: &mut HashMap<usize, usize>) {
    if let Some(name) = crate::domain::kotlin_scopes::plain_name(expression) {
        ends.insert(name.span.start_offset(), statement.span.end_offset());
    }
}

fn declared(node: &SyntaxNode, end: usize, ends: &mut HashMap<usize, usize>) {
    for part in parts(node) {
        if part.kind == "variableDeclaration" {
            if let Some(name) = super::syntax::child(part, "simpleIdentifier") {
                ends.insert(name.span.start_offset(), end);
            }
        } else if part.kind == "multiVariableDeclaration" {
            declared(part, end, ends);
        }
    }
}

/// The `variableDeclaration` names under `node`, for a lambda's parameters.
pub(super) fn declarations(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut names = Vec::new();
    for part in parts(node) {
        if part.kind == "variableDeclaration" {
            names.extend(super::syntax::child(part, "simpleIdentifier"));
        } else {
            names.extend(declarations(part));
        }
    }
    names
}

/// The `functionValueParameter`s of a parameter list.
pub(super) fn parameter_count(parameters: Option<&SyntaxNode>) -> usize {
    parameters.map_or(0, |list| children(list, "functionValueParameter").len())
}
