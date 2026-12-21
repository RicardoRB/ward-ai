//! Loops: `while`, `do`, classic `for` and enhanced `for`.

use super::lowering::{BodyLowering, Lowered};
use super::syntax::{child_of, first_of, may_throw, parts};
use ward_analysis_api::domain::ir::{ControlFlowBuilder, FlowEdgeKind, SyntaxNode};
use ward_analysis_engine::domain::flow::branches::{BranchLowering, LoopBlocks, LoopLowering, loop_body, stepped_loop};

const DO_BODY_INDEX: usize = 1;
const CONDITION_INDEX: usize = 2;
const BODY_INDEX: usize = 4;
const DO_CONDITION_INDEX: usize = 4;

impl BodyLowering {
    pub(super) fn while_statement(
        &mut self,
        inner: &[&SyntaxNode],
        label: Option<&str>,
    ) -> Lowered {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.condition(inner[CONDITION_INDEX], body, after);
        self.loop_body(label, inner[BODY_INDEX], body, after, header)
    }

    pub(super) fn do_statement(&mut self, inner: &[&SyntaxNode], label: Option<&str>) -> Lowered {
        let body = self.flow.new_block();
        let check = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), body, FlowEdgeKind::Normal);
        self.flow.move_to(body);
        self.flow.jumps().push_loop(label, after, check);
        let lowered = self.statement(inner[DO_BODY_INDEX], None);
        self.flow.jumps().pop_frame();
        lowered?;
        self.flow
            .edge(self.flow.current(), check, FlowEdgeKind::Normal);
        self.flow.move_to(check);
        self.condition(inner[DO_CONDITION_INDEX], body, after);
        self.flow.move_to(after);
        Ok(())
    }

    pub(super) fn for_statement(&mut self, inner: &[&SyntaxNode], label: Option<&str>) -> Lowered {
        let control = inner[CONDITION_INDEX];
        match child_of(control, "enhancedForControl") {
            None => self.for_classic(control, label, inner[BODY_INDEX]),
            Some(each) => self.for_each(each, label, inner[BODY_INDEX]),
        }
    }

    fn for_each(&mut self, each: &SyntaxNode, label: Option<&str>, body: &SyntaxNode) -> Lowered {
        let inner = parts(each);
        let iterable = inner[inner.len() - 1];
        self.flow.add(iterable.clone(), may_throw(iterable));
        let header = self.flow.new_block();
        let body_block = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.flow.branch(body_block, after);
        self.flow.move_to(body_block);
        if let Some(binding) = first_of(&inner, "variableDeclaratorId") {
            self.flow.add(binding.clone(), false);
        }
        self.loop_body(label, body, body_block, after, header)
    }

    fn for_classic(
        &mut self,
        control: &SyntaxNode,
        label: Option<&str>,
        body: &SyntaxNode,
    ) -> Lowered {
        let init = child_of(control, "forInit");
        let condition = child_of(control, "expression");
        let update = child_of(control, "expressionList");
        if let Some(init) = init {
            self.flow.add(init.clone(), may_throw(init));
        }
        let header = self.flow.new_block();
        let body_block = self.flow.new_block();
        let step = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        match condition {
            None => self.flow.edge(header, body_block, FlowEdgeKind::Normal),
            Some(condition) => self.condition(condition, body_block, after),
        }
        let blocks = LoopBlocks {
            body: body_block,
            after,
            continue_to: step,
        };
        stepped_loop(self, label, body, blocks, (header, update))
    }

    fn loop_body(
        &mut self,
        label: Option<&str>,
        body: &SyntaxNode,
        body_block: usize,
        after: usize,
        continue_block: usize,
    ) -> Lowered {
        let blocks = LoopBlocks {
            body: body_block,
            after,
            continue_to: continue_block,
        };
        loop_body(self, label, body, blocks)
    }
}

impl LoopLowering for BodyLowering {
    type Failure = String;

    fn flow(&mut self) -> &mut ControlFlowBuilder {
        &mut self.flow
    }

    fn lower_body(&mut self, body: &SyntaxNode) -> Lowered {
        self.statement(body, None)
    }

    fn lower_update(&mut self, update: &SyntaxNode) {
        self.flow.add(update.clone(), may_throw(update));
    }
}
