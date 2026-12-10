//! Functions, classes, lambdas and comprehensions: the nodes that open scopes.

use super::walk::Walk;
use crate::domain::syntax::{children, index_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingKind, ScopeKind};

const PARAMETERS: usize = 2;
const NAME: usize = 1;

impl Walk {
    pub(super) fn function(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let outer = self.builder.current();
        let generic = self.open_type_parameters(node);
        let parameters_at = if generic { PARAMETERS + 1 } else { PARAMETERS };
        let parameters = self.parameters(
            children(&parts[parameters_at], "typedargslist")
                .into_iter()
                .next(),
        );
        if let Some(arrow) = index_of(parts, "->") {
            self.visit(&parts[arrow + 1]);
        }
        self.define_in(outer, &parts[NAME], BindingKind::Function);
        self.builder.open(ScopeKind::Function, node.span);
        for name in parameters {
            self.define(name, BindingKind::Parameter);
        }
        self.visit(&parts[parts.len() - 1]);
        self.builder.close();
        self.close_type_parameters(generic);
    }

    /// Opens the block scope of the type parameters, when the node has them.
    pub(super) fn open_type_parameters(&mut self, node: &SyntaxNode) -> bool {
        let lists = children(node, "typeparams");
        let Some(list) = lists.first() else {
            return false;
        };
        self.builder.open(ScopeKind::Block, node.span);
        for parameter in children(list, "typeparam") {
            let names = children(parameter, "name");
            self.define(names[0], BindingKind::Type);
            for bound in children(parameter, "test") {
                self.visit(bound);
            }
        }
        true
    }

    pub(super) fn close_type_parameters(&mut self, opened: bool) {
        if opened {
            self.builder.close();
        }
    }

    pub(super) fn class_definition(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let outer = self.builder.current();
        let generic = self.open_type_parameters(node);
        for bases in children(node, "arglist") {
            self.visit(bases);
        }
        self.define_in(outer, &parts[NAME], BindingKind::Class);
        self.builder.open(ScopeKind::Class, node.span);
        self.visit(&parts[parts.len() - 1]);
        self.builder.close();
        self.close_type_parameters(generic);
    }

    pub(super) fn lambda(&mut self, node: &SyntaxNode) {
        let parameters = self.parameters(children(node, "varargslist").into_iter().next());
        self.builder.open(ScopeKind::Lambda, node.span);
        for name in parameters {
            self.define(name, BindingKind::Parameter);
        }
        self.visit(&node.children[node.children.len() - 1]);
        self.builder.close();
    }

    pub(super) fn comprehension(&mut self, node: &SyntaxNode) {
        let first = children(node, "comp_for")[0];
        let in_at = index_of(&first.children, "in").map_or(0, |at| at + 1);
        self.visit(&first.children[in_at]);
        self.builder.open(ScopeKind::Comprehension, node.span);
        self.clause(first, true);
        for child in &node.children {
            if !std::ptr::eq(child, first) {
                self.visit(child);
            }
        }
        self.builder.close();
    }

    fn clause(&mut self, clause: &SyntaxNode, first: bool) {
        let parts = &clause.children;
        if clause.kind == "comp_for" {
            let target = index_of(parts, "for").map_or(0, |at| at + 1);
            self.target(&parts[target], true);
            if !first {
                let iterable = index_of(parts, "in").map_or(0, |at| at + 1);
                self.visit(&parts[iterable]);
            }
        } else if clause.kind == "comp_if" {
            self.visit(&parts[1]);
        }
        for next in children(clause, "comp_iter") {
            self.clause(&next.children[0], false);
        }
    }
}
