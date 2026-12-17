//! Short-circuit operators and the conditional operator as branches of the flow.

use super::lowering::BodyLowering;
use super::syntax::{assigned_value, is_logical, is_ternary, may_throw, parts, text, unwrap};
use ward_analysis_api::domain::ir::{FlowEdgeKind, SyntaxNode};

const RIGHT_INDEX: usize = 2;
const TERNARY_ELSE_INDEX: usize = 4;

impl BodyLowering {
    pub(super) fn value_statement(
        &mut self,
        statement: &SyntaxNode,
        expression: &SyntaxNode,
        whole_statement: bool,
    ) {
        let value = unwrap(expression);
        let split = assigned_value(value);
        if !is_logical(split) && !is_ternary(split) {
            self.flow.add(statement.clone(), may_throw(statement));
            return;
        }
        self.emit_value(split);
        self.accesses.skip(split);
        if whole_statement || !std::ptr::eq(split, value) {
            self.flow.add(statement.clone(), may_throw(statement));
        }
    }

    pub(super) fn emit_value(&mut self, expression: &SyntaxNode) {
        let value = unwrap(expression);
        if is_logical(value) {
            self.logical_value(value);
        } else if is_ternary(value) {
            self.ternary_value(value);
        } else {
            self.flow.add(value.clone(), may_throw(value));
        }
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
        self.emit_value(inner[RIGHT_INDEX]);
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
        self.record_fixed(inner[0], true);
        self.emit_value(inner[RIGHT_INDEX]);
        self.flow
            .edge(self.flow.current(), join, FlowEdgeKind::Normal);
        self.flow.move_to(else_block);
        self.record_fixed(inner[0], false);
        self.emit_value(inner[TERNARY_ELSE_INDEX]);
        self.flow
            .edge(self.flow.current(), join, FlowEdgeKind::Normal);
        self.flow.move_to(join);
    }

    pub(super) fn condition(&mut self, expression: &SyntaxNode, if_true: usize, if_false: usize) {
        let value = unwrap(expression);
        if !is_logical(value) {
            self.flow.add(value.clone(), may_throw(value));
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
}
