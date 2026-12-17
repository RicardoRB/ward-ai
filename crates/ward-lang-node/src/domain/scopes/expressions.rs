//! Expressions: names that are read, assignment and update targets, member accesses whose member
//! is no reference, and statements that assign without declaring.

use super::names::name_of;
use super::walk::Walk;
use crate::domain::syntax::{all_of, first_of, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::ReferenceAccess;

const OPTIONAL_CHAIN: &str = "?.";
const EXPRESSION: &str = "singleExpression";
const SINGLE: usize = 1;
const PAIR: usize = 2;
const TRIPLE: usize = 3;

fn is_member_operator(operator: &str) -> bool {
    operator == "." || operator == OPTIONAL_CHAIN
}

fn is_assignment(part: &SyntaxNode) -> bool {
    text(part) == "=" || part.kind == "assignmentOperator"
}

fn updates(found: &[&SyntaxNode]) -> bool {
    found
        .iter()
        .take(PAIR)
        .any(|part| matches!(text(part).as_str(), "++" | "--"))
}

fn is_new_of_name(found: &[&SyntaxNode]) -> bool {
    text(found[0]) == "new" && name_of(found[1]).is_some()
}

/// A declaration `x = value` of a statement without a keyword: a name and an expression.
fn assigns_name(inner: &[&SyntaxNode]) -> bool {
    inner.len() >= PAIR && name_of(inner[0]).is_some() && inner[inner.len() - 1].kind == EXPRESSION
}

impl Walk {
    pub(super) fn expression(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        if found.len() == SINGLE {
            match name_of(node) {
                Some(name) => self.read(name),
                None => self.visit(found[0]),
            }
        } else if found.len() == TRIPLE {
            self.triple(&found);
        } else if found.len() > TRIPLE && is_new_of_name(&found) {
            self.new_of_name(&found);
        } else if found.len() == PAIR && updates(&found) {
            let target = if found[0].children.is_empty() {
                found[1]
            } else {
                found[0]
            };
            self.target(target, true);
        } else {
            for part in found {
                self.visit(part);
            }
        }
    }

    fn triple(&mut self, found: &[&SyntaxNode]) {
        let operator = text(found[1]);
        if is_assignment(found[1]) {
            self.target(found[0], operator != "=");
            self.visit(found[2]);
        } else if is_member_operator(&operator) {
            self.visit(found[0]);
            if operator == OPTIONAL_CHAIN {
                self.optional_tail(found[2]);
            }
        } else if is_new_of_name(found) {
            self.new_of_name(found);
        } else {
            for part in found {
                self.visit(part);
            }
        }
    }

    /// `new Name(args)` or `new Name<T>(args)`: the constructor is read, the rest is walked.
    fn new_of_name(&mut self, found: &[&SyntaxNode]) {
        if let Some(name) = name_of(found[1]) {
            self.read(name);
        }
        for part in &found[2..] {
            self.visit(part);
        }
    }

    fn optional_tail(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        if found.len() == SINGLE && name_of(node).is_some() {
            return;
        }
        if found.first().is_none_or(|first| first.kind != EXPRESSION) {
            self.visit(node);
            return;
        }
        self.optional_tail(found[0]);
        self.optional_rest(&found);
    }

    /// What follows the base of an optional chain: a member name is no read, only a `?.` continues the chain.
    fn optional_rest(&mut self, found: &[&SyntaxNode]) {
        let member = found.len() == TRIPLE && is_member_operator(&text(found[1]));
        if !member {
            for part in found.iter().skip(1) {
                self.visit(part);
            }
        } else if text(found[1]) == OPTIONAL_CHAIN {
            self.optional_tail(found[2]);
        }
    }

    /// Records a read of `name`; a read of `eval` makes the scope open.
    pub(super) fn read(&mut self, name: &SyntaxNode) {
        let word = text(name);
        self.builder
            .reference(&word, name.span, ReferenceAccess::Read);
        if word == "eval" {
            let current = self.builder.current();
            self.builder.mark_open(current);
        }
    }

    pub(super) fn exported_name(&mut self, node: &SyntaxNode) {
        if let Some(name) = parts(node).first().and_then(|first| name_of(first)) {
            self.read(name);
        }
    }

    /// A variable statement without a keyword assigns names it does not declare.
    pub(super) fn undeclared(&mut self, statement: &SyntaxNode) {
        let found = parts(statement);
        if self.pattern_assignment(&found) {
            return;
        }
        let declarations = first_of(&found, "variableDeclarationList")
            .map(|list| all_of(&parts(list), "variableDeclaration"))
            .unwrap_or_default();
        for declaration in declarations {
            let inner = parts(declaration);
            if assigns_name(&inner) {
                self.target(inner[0], false);
                for part in inner.iter().skip(1) {
                    self.visit(part);
                }
            } else {
                for part in inner {
                    self.read_all(part);
                }
            }
        }
    }

    fn pattern_assignment(&mut self, found: &[&SyntaxNode]) -> bool {
        let (Some(pattern), Some(initializer)) = (
            first_of(found, "bindingPattern"),
            first_of(found, "initializer"),
        ) else {
            return false;
        };
        if let Some(value) = parts(initializer).last() {
            self.visit(value);
        }
        self.target(pattern, false);
        true
    }

    fn read_all(&mut self, node: &SyntaxNode) {
        if let Some(name) = name_of(node) {
            self.read(name);
        } else if node.kind == "typeAnnotation" {
            self.types(node);
        } else {
            self.visit(node);
        }
    }
}
