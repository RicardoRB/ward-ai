//! `try`, `with` and `match` statements.

use super::super::syntax::children;
use super::facts::swallows;
use super::lowering::Lowering;
use super::syntax::{child, has_token, is_catch_all, may_throw};
use ward_analysis_api::domain::ir::{FlowEdgeKind, SyntaxNode};

const FIRST_HANDLER: usize = 1;

impl Lowering {
    pub(super) fn try_statement(&mut self, node: &SyntaxNode) {
        let blocks = children(node, "block");
        let handlers = children(node, "except_clause");
        let has_else = has_token(node, "else");
        let has_finally = has_token(node, "finally");
        let else_index = handlers.len() + FIRST_HANDLER;
        self.flow
            .tries()
            .push_try(!handlers.is_empty(), has_finally);
        self.statements(blocks[0]);
        if has_else {
            self.statements(blocks[else_index]);
        }
        self.flow.tries().end_try_body();
        for (index, handler) in handlers.iter().enumerate() {
            self.flow.tries().begin_catch();
            self.flow.add((*handler).clone(), false);
            self.statements(blocks[index + FIRST_HANDLER]);
            self.flow.tries().end_catch();
        }
        self.flow.tries().begin_finally();
        if has_finally {
            self.statements(blocks[else_index + usize::from(has_else)]);
        }
        self.flow.tries().pop_try();
        if let Some(name) = self.relative_to_proof(blocks[0], &blocks[FIRST_HANDLER..else_index]) {
            self.clean(&name, node.span);
        }
    }

    pub(super) fn with_statement(&mut self, node: &SyntaxNode) {
        let items = children(node, "with_item");
        for item in &items {
            self.simple(item, may_throw(item));
        }
        let Some(block) = children(node, "block").first().copied() else {
            return;
        };
        if may_throw(block) && items.iter().any(|item| swallows(item, &self.facts.imports)) {
            self.swallowing(block);
        } else {
            self.statements(block);
        }
    }

    /// A block whose exceptions end it and nothing else, as a `try` with a handler that passes.
    fn swallowing(&mut self, block: &SyntaxNode) {
        self.flow.tries().push_try(true, false);
        self.statements(block);
        self.flow.tries().end_try_body();
        self.flow.tries().begin_catch();
        self.flow.tries().end_catch();
        self.flow.tries().begin_finally();
        self.flow.tries().pop_try();
    }

    pub(super) fn match_statement(&mut self, node: &SyntaxNode) {
        let Some(subject) = child(node, "subject_expr") else {
            return;
        };
        self.simple(subject, may_throw(subject));
        let after = self.flow.new_block();
        let mut exhaustive = false;
        let mut test = self.flow.current();
        for case in children(node, "case_block") {
            let body = self.flow.new_block();
            let catch_all = is_catch_all(case);
            if catch_all {
                self.flow.edge(test, body, FlowEdgeKind::Normal);
            } else {
                self.flow.move_to(test);
                let next = self.flow.new_block();
                self.flow.branch(body, next);
                test = next;
            }
            self.flow.move_to(body);
            self.case_body(case, after);
            if catch_all {
                exhaustive = true;
                break;
            }
        }
        if !exhaustive {
            self.flow.edge(test, after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
    }

    fn case_body(&mut self, case: &SyntaxNode, after: usize) {
        if let Some(patterns) = child(case, "patterns") {
            self.simple(patterns, false);
        }
        if let Some(guard) = child(case, "guard") {
            self.simple(guard, may_throw(guard));
        }
        if let Some(block) = children(case, "block").first() {
            self.statements(block);
        }
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
    }
}
