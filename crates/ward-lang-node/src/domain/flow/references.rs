//! The accesses of expressions, as `NodeReferences` finds them: reads, assignments, increments,
//! shorthand properties and the captures of a nested function or class. A simple assignment writes
//! after its right side; a compound one and an increment read first.

use super::accesses::Accesses;
use super::declarations::literal_of;
use super::syntax::{body, has_token, is_assignment, is_keyword, names_in, simple_target};
use crate::domain::syntax::{parts, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{AccessKind, SyntaxNode, VariableAccess};
use super::BINARY_PARTS;

const METHODS: [&str; 3] = ["generatorMethod", "getAccessor", "setAccessor"];

impl Accesses {
    /// The accesses of an expression: a declaration header, an assignment, or a plain one.
    pub(super) fn single_expression(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let inner = parts(node);
        if inner.len() >= 2 && is_keyword(inner[0]) {
            self.keyword_expression(&inner, found);
        } else if inner.len() == BINARY_PARTS && is_assignment(inner[1]) {
            self.assignment(&inner, found);
        } else if inner.len() == 2 {
            self.unary(node, &inner, found);
        } else if inner.len() == BINARY_PARTS && matches!(text(inner[1]).as_str(), "." | "?.") {
            self.walk(inner[0], found);
        } else {
            self.walk_children(node, found);
        }
    }

    fn unary(&mut self, node: &SyntaxNode, inner: &[&SyntaxNode], found: &mut Vec<VariableAccess>) {
        if is_increment(inner[1]) {
            self.increment(inner[0], found);
        } else if is_increment(inner[0]) {
            self.increment(inner[1], found);
        } else {
            self.walk_children(node, found);
        }
    }

    /// A property reads the variable it names when it is shorthand; a keyed one reads its value; a
    /// method, getter or setter captures the outer variables it names.
    pub(super) fn property_assignment(
        &mut self,
        node: &SyntaxNode,
        found: &mut Vec<VariableAccess>,
    ) {
        let inner = parts(node);
        if has_token(&inner, ":") {
            self.walk(inner[inner.len() - 1], found);
        } else if inner.len() == 1 && METHODS.contains(&inner[0].kind.as_str()) || body(node).is_some() {
            // The JavaScript grammar puts a method's body right under its property.
            self.captures(node, found);
        } else {
            self.walk_children(node, found);
        }
    }

    /// A nested function or class captures each outer variable it names once, where it is made.
    pub(super) fn captures(&self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let mut captured = HashSet::new();
        for name in names_in(node) {
            let written = text(name);
            if let Some(declaration) = self.scopes.resolve(&written)
                && captured.insert(declaration)
            {
                found.push(VariableAccess {
                    name: written,
                    kind: AccessKind::Capture,
                    span: node.span,
                    declaration,
                });
            }
        }
    }

    fn assignment(&mut self, inner: &[&SyntaxNode], found: &mut Vec<VariableAccess>) {
        let target = simple_target(inner[0]);
        let simple = text(inner[1]) == "=";
        if target.is_none()
            && simple
            && let Some(pattern) = literal_of(inner[0])
        {
            self.walk(inner[2], found);
            self.destructure(pattern, found);
            return;
        }
        let Some(target) = target else {
            self.walk(inner[0], found);
            self.walk(inner[2], found);
            return;
        };
        if !simple {
            self.read(Some(target), found);
        }
        self.walk(inner[2], found);
        self.write(Some(target), found);
    }

    fn increment(&mut self, operand: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        let Some(target) = simple_target(operand) else {
            self.walk(operand, found);
            return;
        };
        self.read(Some(target), found);
        self.write(Some(target), found);
    }
}

fn is_increment(part: &SyntaxNode) -> bool {
    matches!(text(part).as_str(), "++" | "--")
}
