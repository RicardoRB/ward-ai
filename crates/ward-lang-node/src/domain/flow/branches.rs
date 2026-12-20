//! Lowers the expressions that split the graph, as `NodeBranches` and `NodeJumps` do: a logical or
//! conditional operator at the top of a statement, on the right of an assignment or declaration,
//! in a condition, or in a returned value.

use super::lowering::Lowering;
use super::shapes::plain_site;
use super::syntax::{assigned_value, is_logical, is_ternary, may_throw, unwrap};
use crate::domain::syntax::{first_of, parts, text};
use ward_analysis_api::domain::ir::{FlowEdgeKind, FlowSiteKind, SyntaxNode};
use super::BINARY_PARTS;

/// The name of the site that marks a statement whose value was made in several blocks.
const SPLIT: &str = "<value-split>";

impl Lowering {
    /// A statement with one expression; its top-level operator, or the one on the right of an
    /// assignment, splits the graph, and the statement then follows the split when it is an
    /// assignment or a return.
    pub(super) fn value_statement(
        &mut self,
        statement: &SyntaxNode,
        expression: &SyntaxNode,
        whole_statement: bool,
    ) {
        let value = unwrap(expression);
        let split = assigned_value(value);
        if !is_logical(split) && !is_ternary(split) {
            self.step(statement, may_throw(statement));
            return;
        }
        self.emit_value(split);
        self.accesses.skip(split);
        self.mark_split(split);
        if whole_statement || !std::ptr::eq(split, value) {
            self.step(statement, may_throw(statement));
        }
    }

    /// Lowers an expression, splitting it at its top-level logical or conditional operator.
    fn emit_value(&mut self, expression: &SyntaxNode) {
        let value = unwrap(expression);
        if is_logical(value) {
            self.logical_value(value);
        } else if is_ternary(value) {
            self.ternary_value(value);
        } else {
            self.step(value, may_throw(value));
        }
    }

    /// A variable statement, whose value splits the graph as that of an assignment does.
    pub(super) fn variable_statement(&mut self, part: &SyntaxNode) {
        if let Some(assigned) = assigned_expression(part) {
            let value = unwrap(assigned);
            if is_logical(value) || is_ternary(value) {
                self.emit_value(value);
                self.accesses.skip(value);
                self.mark_split(value);
            }
        }
        self.step(part, may_throw(part));
    }

    /// Marks the join block with each operand that can be the value.
    fn mark_split(&mut self, expression: &SyntaxNode) {
        let value = unwrap(expression);
        let inner = parts(value);
        if is_ternary(value) {
            self.mark_split(inner[2]);
            self.mark_split(inner[4]);
        } else if is_logical(value) {
            self.mark_split(inner[0]);
            self.mark_split(inner[2]);
        } else {
            let site = plain_site(FlowSiteKind::Call, SPLIT, "", Vec::new(), value.span);
            self.flow.record(Vec::new(), vec![site]);
        }
    }

    /// Branches from the current block on a condition, short-circuiting the logical operators.
    pub(super) fn condition(&mut self, expression: &SyntaxNode, if_true: usize, if_false: usize) {
        let value = unwrap(expression);
        if !is_logical(value) {
            self.step(value, may_throw(value));
            self.flow.branch(if_true, if_false);
            return;
        }
        let inner = parts(value);
        let rhs = self.flow.new_block();
        if text(inner[1]) == "&&" {
            self.condition(inner[0], rhs, if_false);
        } else {
            self.condition(inner[0], if_true, rhs);
        }
        self.flow.move_to(rhs);
        self.condition(inner[2], if_true, if_false);
    }

    fn logical_value(&mut self, value: &SyntaxNode) {
        let inner = parts(value);
        let rhs = self.flow.new_block();
        let join = self.flow.new_block();
        self.emit_value(inner[0]);
        if text(inner[1]) == "&&" {
            self.flow.branch(rhs, join);
        } else {
            self.flow.branch(join, rhs);
        }
        self.flow.move_to(rhs);
        self.emit_value(inner[2]);
        self.flow
            .edge(self.flow.current(), join, FlowEdgeKind::Normal);
        self.flow.move_to(join);
    }

    fn ternary_value(&mut self, value: &SyntaxNode) {
        let inner = parts(value);
        let then_block = self.flow.new_block();
        let else_block = self.flow.new_block();
        let join = self.flow.new_block();
        self.condition(inner[0], then_block, else_block);
        self.flow.move_to(then_block);
        self.emit_value(inner[2]);
        self.flow
            .edge(self.flow.current(), join, FlowEdgeKind::Normal);
        self.flow.move_to(else_block);
        self.emit_value(inner[4]);
        self.flow
            .edge(self.flow.current(), join, FlowEdgeKind::Normal);
        self.flow.move_to(join);
    }

    /// A return, whose value may split the graph.
    pub(super) fn return_statement(&mut self, part: &SyntaxNode) {
        let inner = parts(part);
        match inner.get(1) {
            Some(value) if value.kind == "expressionSequence" => {
                self.value_statement(part, value, true);
            }
            _ => self.step(part, false),
        }
        self.flow.tries().return_from();
    }

    /// The body of an expression-bodied arrow function, as the `return` it stands for.
    pub(super) fn return_value(&mut self, expression: &SyntaxNode) {
        let span = expression.span;
        let mut keyword = SyntaxNode::leaf("token", span);
        keyword.fields = [("text".to_owned(), "return".to_owned())].into();
        let mut value = SyntaxNode::leaf("expressionSequence", span);
        value.children = vec![expression.clone()].into();
        let mut statement = SyntaxNode::leaf("returnStatement", span);
        statement.children = vec![keyword, value].into();
        self.return_statement(&statement);
    }
}

/// The expression the first declarator of a variable statement assigns.
fn assigned_expression(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(statement);
    if let Some(initializer) = first_of(&inner, "initializer") {
        return parts(initializer).last().copied();
    }
    let list = first_of(&inner, "variableDeclarationList")?;
    let declaration = first_of(&parts(list), "variableDeclaration")?;
    let declared = parts(declaration);
    let assigns = declared.len() >= BINARY_PARTS && text(declared[declared.len() - 2]) == "=";
    assigns.then(|| declared[declared.len() - 1])
}
