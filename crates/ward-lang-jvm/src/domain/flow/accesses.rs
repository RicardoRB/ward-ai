//! The variable accesses of a Java body: declarations, reads, writes and captures, resolved
//! against the locals in scope while the lowering enters and leaves blocks.

use super::names::{
    identifier_of, is_assignment, is_operator, name_of_resource, names_in, simple_variable,
};
use super::syntax::{first_of, parts, text};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::{
    AccessKind, Span, SyntaxNode, VariableAccess, VariableAccesses,
};

const BINARY_PARTS: usize = 3;
const PARAMETER_HOLDERS: [&str; 4] = [
    "formalParameters",
    "formalParameterList",
    "formalParameter",
    "lambdaParameters",
];

/// The identity of a node: its kind and where it is.
type NodeKey = (String, usize, usize);

fn key(node: &SyntaxNode) -> NodeKey {
    (
        node.kind.to_string(),
        node.span.start_offset(),
        node.span.end_offset(),
    )
}

/// The locals in scope, innermost last.
struct Locals {
    scopes: Vec<HashMap<String, Span>>,
}

impl Locals {
    fn resolve(&self, name: &str) -> Option<Span> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }
}

/// The accesses of the nodes of one body, and the nodes the lowering asked to skip.
pub(super) struct Accesses {
    locals: RefCell<Locals>,
    skipped: RefCell<HashSet<NodeKey>>,
}

/// The scopes and the names they declare.
impl Accesses {
    pub(super) fn new() -> Rc<Self> {
        Rc::new(Self {
            locals: RefCell::new(Locals {
                scopes: vec![HashMap::new()],
            }),
            skipped: RefCell::new(HashSet::new()),
        })
    }

    pub(super) fn enter_scope(&self) {
        self.locals.borrow_mut().scopes.push(HashMap::new());
    }

    pub(super) fn exit_scope(&self) {
        self.locals.borrow_mut().scopes.pop();
    }

    pub(super) fn skip(&self, node: &SyntaxNode) {
        self.skipped.borrow_mut().insert(key(node));
    }

    pub(super) fn is_skipped(&self, node: &SyntaxNode) -> bool {
        self.skipped.borrow().contains(&key(node))
    }

    pub(super) fn is_local(&self, name: &str) -> bool {
        self.locals.borrow().resolve(name).is_some()
    }

    /// A write then a read of a local, or nothing for a name that is not one.
    pub(super) fn clean(&self, name: &str, span: Span) -> Vec<VariableAccess> {
        let Some(declaration) = self.locals.borrow().resolve(name) else {
            return Vec::new();
        };
        [AccessKind::Write, AccessKind::Read]
            .into_iter()
            .map(|kind| VariableAccess {
                name: name.into(),
                kind,
                span,
                declaration,
            })
            .collect()
    }

    fn declare(&self, name: &SyntaxNode, kind: AccessKind) -> VariableAccess {
        let written = text(name);
        self.locals
            .borrow_mut()
            .scopes
            .last_mut()
            .map(|scope| scope.insert(written.clone(), name.span));
        VariableAccess {
            name: written.into(),
            kind,
            span: name.span,
            declaration: name.span,
        }
    }

    fn declare_with_value(
        &self,
        name: Option<&SyntaxNode>,
        has_value: bool,
        found: &mut Vec<VariableAccess>,
    ) {
        let Some(name) = name else { return };
        found.push(self.declare(name, AccessKind::Declare));
        if has_value {
            self.access(AccessKind::Write, name, name.span, found);
        }
    }

    fn access(
        &self,
        kind: AccessKind,
        name: &SyntaxNode,
        span: Span,
        found: &mut Vec<VariableAccess>,
    ) {
        let written = text(name);
        if let Some(declaration) = self.locals.borrow().resolve(&written) {
            found.push(VariableAccess {
                name: written.into(),
                kind,
                span,
                declaration,
            });
        }
    }
}

/// Walking expressions to find accesses.
impl Accesses {
    /// The accesses `node` makes, itself and below.
    pub(super) fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        found
    }

    fn walk(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        if self.is_skipped(node) {
            return;
        }
        match node.kind.as_str() {
            "variableDeclarator" => self.declarator(node, found),
            "variableDeclaratorId" => {
                self.declare_with_value(identifier_of(Some(node)), true, found)
            }
            "resource" => self.resource(node, found),
            "expression" => self.expression(node, found),
            "primary" => self.primary(node, found),
            "lambdaExpression" | "classBody" => self.captures(node, found),
            _ => node
                .children
                .iter()
                .for_each(|child| self.walk(child, found)),
        }
    }

    fn expression(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let inner = parts(node);
        if inner.len() == BINARY_PARTS && is_assignment(inner[1]) {
            self.assignment(&inner, found);
        } else if inner.len() == 2 && (is_operator(inner[0]) || is_operator(inner[1])) {
            self.increment(&inner, found);
        } else {
            node.children
                .iter()
                .for_each(|child| self.walk(child, found));
        }
    }

    fn primary(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        match simple_variable(node) {
            Some(name) => self.access(AccessKind::Read, name, name.span, found),
            None => node
                .children
                .iter()
                .for_each(|child| self.walk(child, found)),
        }
    }

    fn assignment(&self, inner: &[&SyntaxNode], found: &mut Vec<VariableAccess>) {
        let Some(target) = simple_variable(inner[0]) else {
            self.walk(inner[0], found);
            self.walk(inner[2], found);
            return;
        };
        if text(inner[1]) != "=" {
            self.access(AccessKind::Read, target, target.span, found);
        }
        self.walk(inner[2], found);
        self.access(AccessKind::Write, target, target.span, found);
    }

    fn increment(&self, inner: &[&SyntaxNode], found: &mut Vec<VariableAccess>) {
        let operand = if is_operator(inner[0]) {
            inner[1]
        } else {
            inner[0]
        };
        let Some(target) = simple_variable(operand) else {
            self.walk(operand, found);
            return;
        };
        self.access(AccessKind::Read, target, target.span, found);
        self.access(AccessKind::Write, target, target.span, found);
    }

    fn declarator(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let inner = parts(node);
        let initializer = first_of(&inner, "variableInitializer");
        if let Some(initializer) = initializer {
            self.walk(initializer, found);
        }
        let name = identifier_of(first_of(&inner, "variableDeclaratorId"));
        self.declare_with_value(name, initializer.is_some(), found);
    }

    fn resource(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let inner = parts(node);
        let Some(name) = name_of_resource(&inner) else {
            return;
        };
        let value = first_of(&inner, "expression");
        if let Some(value) = value {
            self.walk(value, found);
        }
        self.declare_with_value(Some(name), value.is_some(), found);
    }

    fn captures(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let mut captured = BTreeSet::new();
        for name in names_in(node) {
            let written = text(name);
            let Some(declaration) = self.locals.borrow().resolve(&written) else {
                continue;
            };
            if captured.insert((declaration.start_offset(), declaration.end_offset())) {
                found.push(VariableAccess {
                    name: written.into(),
                    kind: AccessKind::Capture,
                    span: node.span,
                    declaration,
                });
            }
        }
    }
}

/// Parameters of methods and catch clauses.
impl Accesses {
    pub(super) fn catch_parameter(&self, name: Option<&SyntaxNode>) -> Vec<VariableAccess> {
        let mut found = Vec::new();
        self.declare_with_value(name, true, &mut found);
        found
    }

    pub(super) fn parameters(&self, parameters: Option<&SyntaxNode>) -> Vec<VariableAccess> {
        let mut found = Vec::new();
        if let Some(parameters) = parameters {
            self.collect_parameters(parameters, &mut found);
        }
        found
    }

    fn collect_parameters(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        for child in parts(node) {
            if child.kind == "variableDeclaratorId" {
                if let Some(name) = first_of(&parts(child), "identifier") {
                    found.push(self.declare(name, AccessKind::Parameter));
                }
            } else if child.kind == "identifier" && node.kind == "lambdaParameters" {
                found.push(self.declare(child, AccessKind::Parameter));
            } else if PARAMETER_HOLDERS.contains(&child.kind.as_str()) {
                self.collect_parameters(child, found);
            }
        }
    }
}

/// The accesses finder the control-flow builder asks.
pub(super) struct SharedAccesses(pub(super) Rc<Accesses>);

impl VariableAccesses for SharedAccesses {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        self.0.of(node)
    }
}
