//! The expressions of Kotlin: assignments, member access and names.

use super::walk::Walk;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess};
use ward_analysis_engine::domain::check::text as dotted;

/// The expression levels that a lone name passes through.
const CHAIN: [&str; 15] = [
    "expression",
    "disjunction",
    "conjunction",
    "equalityComparison",
    "comparison",
    "namedInfix",
    "elvisExpression",
    "infixFunctionCall",
    "rangeExpression",
    "additiveExpression",
    "multiplicativeExpression",
    "typeRHS",
    "prefixUnaryExpression",
    "postfixUnaryExpression",
    "atomicExpression",
];

/// The name an expression chain is made of alone, if it is one.
pub(crate) fn plain_name(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = expression;
    while CHAIN.contains(&current.kind.as_str()) && current.children.len() == 1 {
        current = &current.children[0];
    }
    (current.kind == "simpleIdentifier").then_some(current)
}

fn is_update(node: &SyntaxNode) -> bool {
    matches!(dotted(node).as_str(), "++" | "--")
}

impl Walk {
    /// The operator is followed by the line breaks before the value, if it has any.
    pub(super) fn assignment(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [target, operator, value @ ..] if operator.kind == "assignmentOperator" => {
                self.target(target, dotted(operator) != "=");
                value.iter().for_each(|part| self.visit(part));
            }
            _ => self.generic(node),
        }
    }

    fn target(&mut self, expression: &SyntaxNode, compound: bool) {
        let Some(name) = plain_name(expression) else {
            self.visit(expression);
            return;
        };
        let text = dotted(name);
        if compound {
            self.builder
                .reference(&text, name.span, ReferenceAccess::Read);
        }
        self.builder
            .reference(&text, name.span, ReferenceAccess::Write);
    }

    pub(super) fn postfix(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [operand, operator] if is_update(operator) && plain_name(operand).is_some() => {
                self.target(operand, true);
            }
            _ => self.generic(node),
        }
    }

    pub(super) fn prefix(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [operator, operand] if is_update(operator) && plain_name(operand).is_some() => {
                self.target(operand, true);
            }
            _ => self.generic(node),
        }
    }

    /// A member access `a.b`: the name after the dot is not a reference.
    pub(super) fn operation(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        if parts.len() > 1 && parts[0].kind == "memberAccessOperator" {
            let member = &parts[parts.len() - 1];
            member.children.iter().skip(1).for_each(|c| self.visit(c));
        } else {
            self.generic(node);
        }
    }

    pub(super) fn atomic(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [name] if name.kind == "simpleIdentifier" => {
                let scope = self.reads_from.unwrap_or_else(|| self.builder.current());
                self.builder
                    .reference_in(scope, &dotted(name), name.span, ReferenceAccess::Read);
            }
            [keyword, name] if dotted(keyword) == "val" => {
                self.declare(Some(name), BindingKind::Constant, true, &BTreeSet::new());
            }
            _ => self.generic(node),
        }
    }
}
