//! The properties, loops and lambdas of Kotlin bodies.

use super::walk::{Walk, child, has_text, simple};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ScopeKind};
use ward_analysis_engine::domain::check::text as dotted;

const VARIABLE_DECLARATION: &str = "variableDeclaration";
const MULTI_VARIABLE_DECLARATION: &str = "multiVariableDeclaration";

impl Walk {
    pub(super) fn property(&mut self, node: &SyntaxNode) {
        let kind = if has_text(node, "val") {
            BindingKind::Constant
        } else {
            BindingKind::Variable
        };
        let initialized = node
            .children
            .iter()
            .any(|c| c.kind == "expression" || dotted(c) == "by");
        let outside = self.outside_of_own_name(node);
        self.reads_from = outside;
        node.children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "expression" | "getter" | "setter"))
            .for_each(|c| self.visit(c));
        self.reads_from = None;
        let mut flags = BTreeSet::new();
        if node
            .children
            .iter()
            .any(|c| c.kind == "modifierList" && dotted(c).contains("const"))
        {
            flags.insert(BindingFlag::Const);
        }
        self.visible_from = Some(node.span.end_offset());
        for part in &node.children {
            if part.kind == VARIABLE_DECLARATION {
                self.declare(simple(part), kind, initialized, &flags);
            } else if part.kind == MULTI_VARIABLE_DECLARATION {
                flags.insert(BindingFlag::Destructured);
                for entry in entries(part) {
                    self.declare(simple(entry), kind, initialized, &flags);
                }
            }
        }
        self.visible_from = None;
    }

    /// The scope around the class body when a member property is initialized with a plain read of
    /// its own name: the name there is the local of the enclosing function, which wins over a
    /// member.
    fn outside_of_own_name(&self, node: &SyntaxNode) -> Option<usize> {
        let class = self.builder.current();
        if self.builder.kind_of(class) != ScopeKind::Class {
            return None;
        }
        let name = node
            .children
            .iter()
            .find(|c| c.kind == VARIABLE_DECLARATION)
            .and_then(simple)
            .map(dotted)?;
        node.children
            .iter()
            .any(|c| c.kind == "expression" && dotted(c) == name)
            .then(|| self.builder.parent_of(class))
            .flatten()
    }

    pub(super) fn accessor(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Function, node.span);
        // The backing field is given by the language: nobody declares it, so it is never "unused".
        self.builder
            .declare("field", BindingKind::Builtin, node.span, BTreeSet::new());
        let none = BTreeSet::new();
        for part in &node.children {
            if part.kind == "parameter" {
                self.declare(simple(part), BindingKind::Parameter, false, &none);
            } else if part.kind == "simpleIdentifier" && dotted(part) != "setter" {
                self.declare(Some(part), BindingKind::Parameter, false, &none);
            } else {
                self.visit(part);
            }
        }
        self.builder.close();
    }

    pub(super) fn for_loop(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Block, node.span);
        let flags = BTreeSet::from([BindingFlag::Destructured]);
        self.visit_kind(node, "expression");
        for part in &node.children {
            if part.kind == VARIABLE_DECLARATION {
                self.declare(simple(part), BindingKind::Variable, true, &flags);
            } else if part.kind == MULTI_VARIABLE_DECLARATION {
                for entry in entries(part) {
                    self.declare(simple(entry), BindingKind::Variable, true, &flags);
                }
            } else if part.kind != "expression" {
                self.visit(part);
            }
        }
        self.builder.close();
    }

    pub(super) fn catch_block(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Block, node.span);
        self.declare(
            simple(node),
            BindingKind::Parameter,
            false,
            &BTreeSet::new(),
        );
        self.visit_kind(node, "block");
        self.builder.close();
    }

    pub(super) fn lambda(&mut self, node: &SyntaxNode) {
        let explicit = child(node, "lambdaParameters").is_some_and(|p| !p.children.is_empty());
        let scope = self.builder.open(ScopeKind::Lambda, node.span);
        if !explicit {
            self.builder.mark_open(scope);
            self.builder
                .declare("it", BindingKind::Parameter, node.span, BTreeSet::new());
        }
        for part in &node.children {
            if part.kind == "lambdaParameters" {
                self.lambda_parameters(part);
            } else {
                self.visit(part);
            }
        }
        self.builder.close();
    }

    fn lambda_parameters(&mut self, node: &SyntaxNode) {
        let none = BTreeSet::new();
        let destructured = BTreeSet::from([BindingFlag::Destructured]);
        for parameter in node.children.iter().filter(|c| c.kind == "lambdaParameter") {
            for part in &parameter.children {
                if part.kind == VARIABLE_DECLARATION {
                    self.declare(simple(part), BindingKind::Parameter, false, &none);
                } else if part.kind == MULTI_VARIABLE_DECLARATION {
                    for entry in entries(part) {
                        self.declare(simple(entry), BindingKind::Parameter, false, &destructured);
                    }
                }
            }
        }
    }

    pub(super) fn object_literal(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if part.kind == "classBody" {
                self.scoped(part, ScopeKind::Class, true);
            } else {
                self.visit(part);
            }
        }
    }
}

/// The variable declarations of a destructuring declaration.
fn entries(node: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    node.children
        .iter()
        .filter(|c| c.kind == VARIABLE_DECLARATION)
}
