//! Short-circuit operators and the conditional operator as branches of the flow.

use super::lowering::BodyLowering;
use super::syntax::{assigned_value, is_logical, is_ternary, may_throw, parts, text, unwrap};
use ward_analysis_api::domain::ir::{ControlFlowBuilder, SyntaxNode};
use ward_analysis_engine::domain::flow::branches::{
    BranchLowering, ShortCircuit, logical_condition, logical_value, ternary_value,
};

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
}

impl BranchLowering for BodyLowering {
    fn flow(&mut self) -> &mut ControlFlowBuilder {
        &mut self.flow
    }

    fn emit_value(&mut self, expression: &SyntaxNode) {
        let value = unwrap(expression);
        let inner = parts(value);
        if is_logical(value) {
            let operator = ShortCircuit::of(&text(inner[1]));
            logical_value(self, inner[0], operator, inner[RIGHT_INDEX]);
        } else if is_ternary(value) {
            ternary_value(self, inner[0], inner[RIGHT_INDEX], inner[TERNARY_ELSE_INDEX]);
        } else {
            self.flow.add(value.clone(), may_throw(value));
        }
    }

    fn condition(&mut self, expression: &SyntaxNode, if_true: usize, if_false: usize) {
        let value = unwrap(expression);
        if !is_logical(value) {
            self.flow.add(value.clone(), may_throw(value));
            self.flow.branch(if_true, if_false);
            return;
        }
        let inner = parts(value);
        let operator = ShortCircuit::of(&text(inner[1]));
        logical_condition(self, inner[0], operator, inner[RIGHT_INDEX], (if_true, if_false));
    }

    fn enter_arm(&mut self, condition: &SyntaxNode, taken: bool) {
        self.record_fixed(condition, taken);
    }
}
