//! The expressions of a Java walk: assignments, updates, patterns, names and switch labels.

use super::walk::{Walk, identifier_of, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess};

const ASSIGNMENTS: [&str; 12] = [
    "=", "+=", "-=", "*=", "/=", "&=", "|=", "^=", ">>=", ">>>=", "<<=", "%=",
];
const UPDATES: [&str; 2] = ["++", "--"];
const IDENTIFIER: &str = "identifier";
const EXPRESSION: &str = "expression";
const TRIPLE: usize = 3;

fn updates(parts: &[SyntaxNode]) -> bool {
    UPDATES.contains(&text(&parts[0]).as_str()) || UPDATES.contains(&text(&parts[1]).as_str())
}

/// The identifier an expression is made of alone, if any.
fn plain_name(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = expression;
    while current.children.len() == 1 && current.kind != IDENTIFIER {
        current = &current.children[0];
    }
    (current.kind == IDENTIFIER).then_some(current)
}

fn find_kind<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|c| find_kind(c, kind))
}

impl Walk {
    pub(super) fn expression(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        if parts.len() == TRIPLE && ASSIGNMENTS.contains(&text(&parts[1]).as_str()) {
            self.target(&parts[0], text(&parts[1]) != "=");
            self.visit(&parts[2]);
        } else if parts.len() == 2 && updates(parts) {
            let target = if parts[0].kind == EXPRESSION {
                &parts[0]
            } else {
                &parts[1]
            };
            self.target(target, true);
        } else if parts.len() == TRIPLE && text(&parts[1]) == "instanceof" {
            self.visit(&parts[0]);
            self.pattern_binding(&parts[2]);
        } else {
            self.generic(node);
        }
    }

    fn target(&mut self, expression: &SyntaxNode, compound: bool) {
        let Some(name) = plain_name(expression) else {
            return self.visit(expression);
        };
        let written = text(name);
        if compound {
            self.builder
                .reference(&written, name.span, ReferenceAccess::Read);
        }
        self.builder
            .reference(&written, name.span, ReferenceAccess::Write);
    }

    fn pattern_binding(&mut self, ty: &SyntaxNode) {
        let Some(pattern) = find_kind(ty, "classType") else {
            return;
        };
        let names: Vec<&SyntaxNode> = pattern
            .children
            .iter()
            .filter(|c| c.kind == "typeIdentifier")
            .collect();
        if names.len() > 1 {
            self.declare_opt(
                names.last().copied(),
                BindingKind::Variable,
                false,
                false,
                true,
            );
        }
    }

    pub(super) fn pattern(&mut self, node: &SyntaxNode) {
        let outer = self.in_pattern;
        self.in_pattern = true;
        self.generic(node);
        self.in_pattern = outer;
    }

    pub(super) fn primary(&mut self, node: &SyntaxNode) {
        let name = if node.children.len() == 1 {
            identifier_of(node)
        } else {
            None
        };
        match name {
            Some(name) => self
                .builder
                .reference(&text(name), name.span, ReferenceAccess::Read),
            None => self.generic(node),
        }
    }

    pub(super) fn method_call(&mut self, node: &SyntaxNode) {
        node.children
            .iter()
            .filter(|p| p.kind != IDENTIFIER)
            .for_each(|p| self.visit(p));
    }

    pub(super) fn switch_rule(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if part.kind == "expressionList" {
                part.children
                    .iter()
                    .filter(|label| label.kind != EXPRESSION || plain_name(label).is_none())
                    .for_each(|label| self.visit(label));
            } else if !(part.kind == EXPRESSION && plain_name(part).is_some()) {
                self.visit(part);
            }
        }
    }
}
