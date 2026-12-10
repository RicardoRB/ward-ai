//! `while` and `for` statements.

use super::super::syntax::children;
use super::lowering::Lowering;
use super::syntax::{always_runs, child, is_always_true, may_throw};
use ward_analysis_api::domain::ir::{FlowEdgeKind, SyntaxNode};

const ELSE_BLOCK: usize = 1;

impl Lowering {
    pub(super) fn while_statement(&mut self, node: &SyntaxNode) {
        let (Some(condition), blocks) = (child(node, "namedexpr_test"), children(node, "block"))
        else {
            return;
        };
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        let otherwise = if blocks.len() > ELSE_BLOCK {
            self.flow.new_block()
        } else {
            after
        };
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.simple(condition, may_throw(condition));
        if is_always_true(condition) {
            self.flow.edge(header, body, FlowEdgeKind::Normal);
        } else {
            self.flow.branch(body, otherwise);
        }
        self.looped(body, after, header, blocks[0]);
        self.else_clause(&blocks, otherwise, after);
    }

    pub(super) fn for_statement(&mut self, node: &SyntaxNode) {
        let (Some(iterable), Some(target)) =
            (child(node, "testlist_star_expr"), child(node, "exprlist"))
        else {
            return;
        };
        let blocks = children(node, "block");
        let runs = always_runs(iterable);
        self.simple(iterable, may_throw(iterable));
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        let otherwise = if blocks.len() > ELSE_BLOCK {
            self.flow.new_block()
        } else {
            after
        };
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        if runs {
            self.flow.edge(header, body, FlowEdgeKind::Normal);
        } else {
            self.flow.branch(body, otherwise);
        }
        self.flow.move_to(body);
        self.accesses.plan(target, true);
        self.simple(target, false);
        self.looped(body, after, header, blocks[0]);
        if runs {
            self.flow
                .edge(self.flow.current(), otherwise, FlowEdgeKind::Normal);
        }
        self.else_clause(&blocks, otherwise, after);
    }

    fn looped(&mut self, body: usize, after: usize, header: usize, block: &SyntaxNode) {
        self.flow.move_to(body);
        self.flow.jumps().push_loop(None, after, header);
        self.statements(block);
        self.flow.jumps().pop_frame();
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
    }

    fn else_clause(&mut self, blocks: &[&SyntaxNode], otherwise: usize, after: usize) {
        if blocks.len() > ELSE_BLOCK {
            self.flow.move_to(otherwise);
            self.statements(blocks[ELSE_BLOCK]);
            self.flow
                .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
    }
}
