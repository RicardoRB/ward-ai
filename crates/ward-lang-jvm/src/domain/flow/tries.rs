//! `try`, `synchronized` and the jumps: `return`, `throw`, `break`, `continue` and `yield`.

use super::lowering::{BodyLowering, Lowered};
use super::syntax::{all_of, child_of, first_of, may_throw, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

const LOCK_INDEX: usize = 2;
const BODY_INDEX: usize = 4;
const VALUE_INDEX: usize = 1;
const LABEL_INDEX: usize = 1;
const MIN_WITH_OPERAND: usize = 2;

fn require_block(node: Option<&SyntaxNode>) -> Result<&SyntaxNode, String> {
    node.filter(|n| n.kind == "block")
        .ok_or_else(|| "expected a block".to_owned())
}

fn jump_label(inner: &[&SyntaxNode]) -> Option<String> {
    (inner.len() > MIN_WITH_OPERAND).then(|| text(inner[LABEL_INDEX]))
}

impl BodyLowering {
    pub(super) fn try_statement(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let catches = all_of(inner, "catchClause");
        let finally_block = first_of(inner, "finallyBlock");
        let resources = first_of(inner, "resourceSpecification");
        self.flow
            .tries()
            .push_try(!catches.is_empty(), finally_block.is_some());
        if let Some(resources) = resources {
            self.add_resources(resources);
        }
        self.block_statements(require_block(first_of(inner, "block"))?)?;
        self.flow.tries().end_try_body();
        for catch in catches {
            self.flow.tries().begin_catch();
            self.catch_clause(catch)?;
            self.flow.tries().end_catch();
        }
        self.flow.tries().begin_finally();
        if let Some(block) = finally_block {
            self.block_statements(require_block(child_of(block, "block"))?)?;
        }
        self.flow.tries().pop_try();
        Ok(())
    }

    pub(super) fn synchronized_statement(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let lock = inner[LOCK_INDEX];
        self.flow.add(lock.clone(), may_throw(lock));
        self.block_statements(require_block(Some(inner[BODY_INDEX]))?)
    }

    fn catch_clause(&mut self, clause: &SyntaxNode) -> Lowered {
        self.accesses.enter_scope();
        let name = child_of(clause, "identifier");
        self.flow
            .record(self.accesses.catch_parameter(name), Vec::new());
        let lowered =
            require_block(child_of(clause, "block")).and_then(|block| self.block_statements(block));
        self.accesses.exit_scope();
        lowered
    }

    fn add_resources(&mut self, specification: &SyntaxNode) {
        let Some(resources) = child_of(specification, "resources") else {
            return;
        };
        for resource in all_of(&parts(resources), "resource") {
            self.flow.add(resource.clone(), true);
        }
    }

    pub(super) fn return_statement(&mut self, node: &SyntaxNode, inner: &[&SyntaxNode]) {
        self.record_regions(node);
        if inner.len() > MIN_WITH_OPERAND {
            self.value_statement(node, inner[VALUE_INDEX], true);
        } else {
            self.flow.add(node.clone(), false);
        }
        self.flow.tries().return_from();
    }

    pub(super) fn throw_statement(&mut self, node: &SyntaxNode) {
        self.record_regions(node);
        self.flow.add(node.clone(), true);
        self.flow.tries().throw_out();
    }

    pub(super) fn break_statement(&mut self, node: &SyntaxNode, inner: &[&SyntaxNode]) {
        self.flow.add(node.clone(), false);
        self.flow.jumps().break_to(jump_label(inner).as_deref());
    }

    pub(super) fn continue_statement(&mut self, node: &SyntaxNode, inner: &[&SyntaxNode]) {
        self.flow.add(node.clone(), false);
        self.flow.jumps().continue_to(jump_label(inner).as_deref());
    }

    pub(super) fn yield_statement(&mut self, node: &SyntaxNode) {
        self.flow.add(node.clone(), may_throw(node));
        // A yield outside a switch has no block to jump to; the flow just ends there.
        if let Err(error) = self.flow.jumps().yield_to() {
            log::debug!("event=yield_without_switch error={error}");
        }
    }

    pub(super) fn plain_statement(&mut self, node: &SyntaxNode) {
        self.flow.add(node.clone(), may_throw(node));
    }
}
