//! The accesses of declarations, as `NodeDeclarations` and `NodePatternWrites` find them: variable
//! statements, loop header declarations, function names and destructuring writes. A declaration
//! with a value writes it at the declaration.

use super::accesses::Accesses;
use super::syntax::{bindings, has_token, is_assignment, is_name, leaf_of, modifies};
use crate::domain::syntax::{all_of, first_of, parts, text};
use ward_analysis_api::domain::ir::{AccessKind, SyntaxNode, VariableAccess};
use super::BINARY_PARTS;

const PATTERN_KINDS: [&str; 4] = [
    "objectLiteral",
    "arrayLiteral",
    "elementList",
    "arrayElement",
];

/// The object or array literal a destructuring target is made of.
pub(super) fn literal_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut target = node;
    while matches!(target.kind.as_str(), "singleExpression" | "bindingPattern")
        && parts(target).len() == 1
    {
        target = parts(target)[0];
    }
    matches!(target.kind.as_str(), "objectLiteral" | "arrayLiteral").then_some(target)
}

impl Accesses {
    /// A variable statement declares its names when it has a modifier, on it or on its list.
    pub(super) fn variable_statement(
        &mut self,
        node: &SyntaxNode,
        found: &mut Vec<VariableAccess>,
    ) {
        let Some(list) = first_of(&parts(node), "variableDeclarationList") else {
            if !self.pattern_assignment(node, found) {
                self.walk_children(node, found);
            }
            return;
        };
        self.declaration_list(list, modifies(node) || modifies(list), found);
    }

    /// A `using` declaration binds its names like a `const`.
    pub(super) fn using_declaration(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        if let Some(list) = first_of(&parts(node), "variableDeclarationList") {
            self.declaration_list(list, true, found);
        }
    }

    /// Adds the declarators of a list, each declaring its names when the list has a modifier.
    pub(super) fn declaration_list(
        &mut self,
        list: &SyntaxNode,
        declares: bool,
        found: &mut Vec<VariableAccess>,
    ) {
        for declaration in all_of(&parts(list), "variableDeclaration") {
            self.declarator(declaration, declares, found);
        }
    }

    /// `let x = e` or `const x` inside a for header.
    pub(super) fn keyword_expression(
        &mut self,
        inner: &[&SyntaxNode],
        found: &mut Vec<VariableAccess>,
    ) {
        let binding = inner[1];
        let bound = parts(binding);
        if bound.len() == BINARY_PARTS && is_assignment(bound[1]) {
            self.walk(bound[2], found);
            for name in bindings(bound[0]) {
                found.push(self.scopes.declare(name, AccessKind::Declare));
                self.scopes
                    .access(AccessKind::Write, name, name.span, found);
            }
            return;
        }
        for name in bindings(binding) {
            found.push(self.scopes.declare(name, AccessKind::Declare));
        }
    }

    /// Declares the name of a function declaration, which is hoisted but no access of its own.
    pub(super) fn declare_function_name(&mut self, node: &SyntaxNode) {
        if node.kind != "functionDeclaration" {
            return;
        }
        if let Some(leaf) = first_of(&parts(node), "identifier").and_then(leaf_of) {
            self.scopes.declare(leaf, AccessKind::Declare);
        }
    }

    fn declarator(
        &mut self,
        declaration: &SyntaxNode,
        declares: bool,
        found: &mut Vec<VariableAccess>,
    ) {
        let inner = parts(declaration);
        let assigns = has_token(&inner, "=");
        if !declares && !assigns {
            self.walk_children(declaration, found);
            return;
        }
        if assigns {
            self.walk(inner[inner.len() - 1], found);
        }
        for name in bindings(inner[0]) {
            if declares {
                found.push(self.scopes.declare(name, AccessKind::Declare));
            }
            if assigns {
                self.scopes
                    .access(AccessKind::Write, name, name.span, found);
            }
        }
    }
}

/// Destructuring patterns.
impl Accesses {
    /// `[a] = value` at the start of a statement, which the grammar reads as a variable statement
    /// without a keyword: the value is read, then the pattern's names written.
    fn pattern_assignment(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) -> bool {
        let inner = parts(node);
        let (Some(pattern), Some(initializer)) = (
            first_of(&inner, "bindingPattern"),
            first_of(&inner, "initializer"),
        ) else {
            return false;
        };
        let Some(literal) = literal_of(pattern) else {
            return false;
        };
        if let Some(value) = parts(initializer).last() {
            self.walk(value, found);
        }
        self.destructure(literal, found);
        true
    }

    /// Writes the names of a pattern, whose value the caller has already read.
    pub(super) fn destructure(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        if is_name(&node.kind) {
            self.write(leaf_of(node), found);
            return;
        }
        let inner = parts(node);
        let single = node.kind == "singleExpression";
        if node.kind == "propertyAssignment" {
            self.pattern_property(&inner, found);
        } else if single && inner.len() == BINARY_PARTS && text(inner[1]) == "=" {
            self.walk(inner[2], found);
            self.destructure(inner[0], found);
        } else if PATTERN_KINDS.contains(&node.kind.as_str()) || single && inner.len() == 1 {
            for child in &node.children {
                self.destructure(child, found);
            }
        } else {
            self.walk(node, found);
        }
    }

    fn pattern_property(&mut self, inner: &[&SyntaxNode], found: &mut Vec<VariableAccess>) {
        if has_token(inner, ":") {
            let key = inner[0];
            if !is_name(&key.kind) && key.kind != "propertyName" {
                self.walk(key, found);
            }
            self.destructure(inner[inner.len() - 1], found);
        } else if has_token(inner, "=") {
            self.walk(inner[2], found);
            self.write(leaf_of(inner[0]), found);
        } else {
            for part in inner {
                self.destructure(part, found);
            }
        }
    }

    pub(super) fn read(&self, name: Option<&SyntaxNode>, found: &mut Vec<VariableAccess>) {
        if let Some(name) = name {
            self.scopes.access(AccessKind::Read, name, name.span, found);
        }
    }

    pub(super) fn write(&self, name: Option<&SyntaxNode>, found: &mut Vec<VariableAccess>) {
        if let Some(name) = name {
            self.scopes
                .access(AccessKind::Write, name, name.span, found);
        }
    }
}
