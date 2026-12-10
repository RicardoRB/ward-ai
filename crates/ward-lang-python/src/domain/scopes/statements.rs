//! Statements that bind or read names: assignments, loops, `with`, `except`, `del` and `type`.

use super::walk::Walk;
use crate::domain::syntax::{
    children, elements, identifier, index_of, is_list, plain_name, unwrap,
};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess};

const TARGET_AFTER_AS: usize = 2;
const NAMED_EXPRESSION_PARTS: usize = 3;

impl Walk {
    pub(super) fn assignment(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        if parts.len() == 1 {
            self.visit(&parts[0]);
        } else if parts[1].kind == "annassign" {
            self.annotated(&parts[0], &parts[1]);
        } else if parts[1].kind == "augassign" {
            self.augmented(parts);
        } else {
            self.visit(&parts[parts.len() - 1]);
            for target in parts[..parts.len() - 1].iter().step_by(2) {
                self.target(target, false);
            }
        }
    }

    pub(super) fn named_expression(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        if parts.len() != NAMED_EXPRESSION_PARTS {
            for part in parts {
                self.visit(part);
            }
            return;
        }
        self.visit(&parts[NAMED_EXPRESSION_PARTS - 1]);
        match plain_name(&parts[0]) {
            Some(name) => self.walrus(name),
            None => self.visit(&parts[0]),
        }
    }

    fn annotated(&mut self, target: &SyntaxNode, annotation: &SyntaxNode) {
        for child in children(annotation, "test") {
            self.visit(child);
        }
        match plain_name(target) {
            Some(name) => self.assign(name, false),
            None => self.visit(target),
        }
    }

    fn augmented(&mut self, parts: &[SyntaxNode]) {
        self.visit(&parts[parts.len() - 1]);
        self.visit(&parts[0]);
        if let Some(name) = plain_name(&parts[0]) {
            self.assign(name, false);
        }
    }

    pub(super) fn for_loop(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let in_at = index_of(parts, "in").unwrap_or(0);
        self.visit(&parts[in_at + 1]);
        self.target(&parts[in_at - 1], true);
        for part in parts.iter().skip(in_at + 2) {
            self.visit(part);
        }
    }

    pub(super) fn with_item(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        self.visit(&parts[0]);
        if parts.len() > TARGET_AFTER_AS {
            self.target(&parts[TARGET_AFTER_AS], false);
        }
    }

    pub(super) fn except_clause(&mut self, node: &SyntaxNode) {
        for part in children(node, "test") {
            self.visit(part);
        }
        for name in children(node, "name") {
            self.assign(name, false);
        }
    }

    pub(super) fn delete(&mut self, node: &SyntaxNode) {
        let targets = unwrap(&node.children[1]);
        let listed = if is_list(targets) {
            elements(targets)
        } else {
            vec![targets]
        };
        for element in listed {
            match plain_name(element) {
                Some(name) => {
                    self.builder
                        .reference(&identifier(name), name.span, ReferenceAccess::Delete);
                }
                None => self.visit(element),
            }
        }
    }

    pub(super) fn type_alias(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let outer = self.builder.current();
        let generic = self.open_type_parameters(node);
        self.visit(&parts[parts.len() - 1]);
        self.close_type_parameters(generic);
        self.define_in(outer, &parts[1], BindingKind::Type);
    }
}
