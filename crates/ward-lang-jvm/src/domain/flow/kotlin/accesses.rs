//! The variable accesses of a Kotlin body: those of its locals, from the resolved names of the
//! file, and the implicit reads of an extension receiver.

use crate::domain::tree_shapes::BINARY_PARTS;
use super::syntax::{children, contains, parts, text};
use super::view::View;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses};
use ward_analysis_api::domain::scope::{ReferenceAccess, UnitScopes};
use ward_analysis_engine::domain::flow::ScopedAccesses;

/// The accesses of the nodes of one body.
pub(super) struct Accesses {
    locals: ScopedAccesses,
    scopes: Arc<UnitScopes>,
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
            locals: ScopedAccesses::new(&scopes, body, nested, hints.0),
            scopes,
            implicit: hints.1,
            view,
        }
    }

    /// A write and a read of the local `name` declared within `within`, at `at`.
    pub(super) fn clean(&self, name: &str, within: Span, at: Span) -> Vec<VariableAccess> {
        let declaration = self
            .locals
            .locals(&within)
            .filter(|reference| reference.name == name)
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

    /// The clean write of a `name` that is one of a few literals. None when the variable is
    /// assigned besides its declaration: a nested body may do so at any time.
    pub(super) fn fixed_clean(&self, name: &str, within: Span, at: Span) -> Vec<VariableAccess> {
        let found = self.clean(name, within, at);
        if found.first().is_some_and(|access| self.reassigned(access)) {
            return Vec::new();
        }
        found
    }

    fn reassigned(&self, access: &VariableAccess) -> bool {
        self.scopes.references().iter().any(|reference| {
            reference.access == ReferenceAccess::Write
                && reference.span != access.declaration
                && reference.resolved.as_ref().is_some_and(|binding| binding.declaration == access.declaration)
        })
    }
}

impl VariableAccesses for Accesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let span = node.span;
        let mut found = self.locals.ordered(&span);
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
