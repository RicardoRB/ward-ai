//! Statements that declare names: variable statements, `using` declarations, loops and `catch`
//! clauses; and `with`, which makes its scope open.

use super::walk::Walk;
use crate::domain::syntax::{all_of, first_of, parts, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ScopeKind};

const CONST: &str = "const";
const HOIST_TARGETS: [ScopeKind; 3] = [ScopeKind::Function, ScopeKind::Lambda, ScopeKind::Module];
const SINGLE: &str = "singleExpression";
const INDEX_ACCESS: usize = 4;

fn modifier_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let found = parts(node);
    first_of(&found, "varModifier").or_else(|| {
        first_of(&found, "variableDeclarationList")
            .and_then(|list| first_of(&parts(list), "varModifier"))
    })
}

fn declarations(statement: &SyntaxNode) -> Vec<&SyntaxNode> {
    let list = if statement.kind == "variableDeclarationList" {
        Some(statement)
    } else {
        first_of(&parts(statement), "variableDeclarationList")
    };
    // a `using` declaration of JavaScript holds its declarations without a list
    all_of(&parts(list.unwrap_or(statement)), "variableDeclaration")
}

fn is_iterator(part: &SyntaxNode) -> bool {
    matches!(text(part).as_str(), "in" | "of")
}

fn is_catch_parameter(part: &SyntaxNode) -> bool {
    matches!(
        part.kind.as_str(),
        "assignable" | "identifier" | "objectLiteral" | "arrayLiteral"
    )
}

/// The flags and kind of a name a declaration keyword binds.
fn keyword_binding(keyword: &str) -> (BTreeSet<BindingFlag>, BindingKind) {
    let mut flags = BTreeSet::from([if keyword == "var" {
        BindingFlag::Hoisted
    } else {
        BindingFlag::Lexical
    }]);
    if keyword == CONST {
        flags.insert(BindingFlag::Const);
        (flags, BindingKind::Constant)
    } else {
        (flags, BindingKind::Variable)
    }
}

impl Walk {
    fn scope_for(&self, keyword: &str) -> usize {
        if keyword == "var" {
            self.builder.nearest(&HOIST_TARGETS)
        } else {
            self.builder.current()
        }
    }

    pub(super) fn loop_statement(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Block, node.span);
        let found = parts(node);
        for (index, part) in found.iter().enumerate() {
            if is_iterator(part) && index > 0 && found[index - 1].kind == SINGLE {
                self.iterated_target(found[index - 1]);
            } else if !(index + 1 < found.len()
                && is_iterator(found[index + 1])
                && part.kind == SINGLE)
            {
                self.visit(part);
            }
        }
        self.builder.close();
    }

    fn iterated_target(&mut self, target: &SyntaxNode) {
        let found = parts(target);
        let keyword = found.first().map(|part| text(part)).unwrap_or_default();
        let declares = found.len() == INDEX_ACCESS
            && matches!(keyword.as_str(), CONST | "let" | "var")
            && text(found[1]) == "[";
        if declares {
            let (flags, kind) = keyword_binding(&keyword);
            let scope = self.scope_for(&keyword);
            self.declare_pattern(found[2], scope, kind, &flags, true);
        } else {
            self.target(target, false);
        }
    }

    pub(super) fn with_statement(&mut self, node: &SyntaxNode) {
        let current = self.builder.current();
        self.builder.mark_open(current);
        self.generic(node);
    }

    pub(super) fn catch_clause(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Block, node.span);
        for part in parts(node) {
            if is_catch_parameter(part) {
                let scope = self.builder.current();
                self.declare_pattern(part, scope, BindingKind::Parameter, &BTreeSet::new(), false);
            } else {
                self.visit(part);
            }
        }
        self.builder.close();
    }

    pub(super) fn variable_statement(&mut self, node: &SyntaxNode) {
        let Some(modifier) = modifier_of(node) else {
            self.undeclared(node);
            return;
        };
        let keyword = text(modifier);
        for declaration in declarations(node) {
            self.declare_variable(declaration, &keyword, false);
        }
    }

    pub(super) fn using_declaration(&mut self, node: &SyntaxNode) {
        for declaration in declarations(node) {
            self.declare_variable(declaration, CONST, false);
        }
    }

    pub(super) fn loop_declaration(&mut self, node: &SyntaxNode) {
        let keyword = modifier_of(node).map_or_else(|| "let".to_owned(), text);
        for declaration in all_of(&parts(node), "variableDeclaration") {
            self.declare_variable(declaration, &keyword, true);
        }
    }

    fn declare_variable(&mut self, declaration: &SyntaxNode, keyword: &str, in_loop: bool) {
        let found = parts(declaration);
        let scope = self.scope_for(keyword);
        let (mut flags, kind) = keyword_binding(keyword);
        if self.exporting && self.exports_from(scope) {
            flags.insert(BindingFlag::Exported);
        }
        self.visit_initializer(declaration, &found);
        if let Some(pattern) = found.first() {
            self.declare_pattern(pattern, scope, kind, &flags, in_loop);
        }
    }

    fn visit_initializer(&mut self, declaration: &SyntaxNode, found: &[&SyntaxNode]) {
        let generic = first_of(found, "typeParameters").is_some();
        if generic {
            self.builder.open(ScopeKind::Function, declaration.span);
        }
        for part in found.iter().skip(1) {
            self.visit(part);
        }
        if generic {
            self.builder.close();
        }
    }
}
