//! Lowers the statements of one C# body into a control-flow graph. A nested function is a body of
//! its own, so it is left out, and a lambda is part of the statement that holds it. `goto` is a
//! step that does not move control to its label. shortcut: an exception filter and a `when` guard
//! are steps, not branches; upgrade when a rule needs their paths.

use crate::domain::syntax::{child, children, has_token};
use ward_analysis_api::domain::ir::{
    ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, FlowSites, Span, SyntaxNode,
    VariableAccess, VariableAccesses,
};

const WRAPPERS: &[&str] = &[
    "statement",
    "embedded_statement",
    "selection_statement",
    "iteration_statement",
    "jump_statement",
    "method_body",
    "accessor_body",
    "statement_list",
    "global_statement",
];
const GUARDED: &[&str] = &[
    "lock_statement",
    "using_statement",
    "checked_statement",
    "unchecked_statement",
    "unsafe_statement",
    "fixed_statement",
];

/// The lowering of one body.
pub struct BodyLowering {
    flow: ControlFlowBuilder,
}

impl BodyLowering {
    /// Starts the lowering of one body with its accesses and sites.
    #[must_use]
    pub fn new(accesses: Box<dyn VariableAccesses>, sites: Box<dyn FlowSites>) -> Self {
        Self {
            flow: ControlFlowBuilder::with(accesses, sites),
        }
    }

    /// Lowers `body` into the graph named `name`; `entry` holds the parameter accesses.
    #[must_use]
    pub fn lower(
        mut self,
        name: &str,
        entry: Vec<VariableAccess>,
        body: &SyntaxNode,
        span: Span,
    ) -> Option<ControlFlowGraph> {
        self.flow.record(entry, Vec::new());
        self.statement(body);
        self.flow.build(name, span).ok()
    }

    fn statement(&mut self, node: &SyntaxNode) {
        let kind = node.kind.as_str();
        match kind {
            "block" => {
                if let Some(list) = child(node, "statement_list") {
                    self.statement(list);
                }
            }
            "if_statement" => self.if_statement(node),
            "labeled_statement" => {
                if let Some(inner) = child(node, "statement") {
                    self.statement(inner);
                }
            }
            "declaration_statement" => {
                if child(node, "local_function_declaration").is_none() {
                    self.flow.add(node.clone(), true);
                }
            }
            "empty_statement" | "local_function_declaration" => {}
            "while_statement" => self.while_statement(node),
            "do_statement" => self.do_statement(node),
            "for_statement" => self.for_statement(node),
            "foreach_statement" => self.foreach_statement(node),
            "switch_statement" => self.switch_statement(node),
            "try_statement" => self.try_statement(node),
            _ => self.other(node, kind),
        }
    }

    fn other(&mut self, node: &SyntaxNode, kind: &str) {
        if self.jump(node, kind) {
            return;
        }
        if GUARDED.contains(&kind) {
            self.guarded(node);
        } else if WRAPPERS.contains(&kind) {
            for c in &node.children {
                self.statement(c);
            }
        } else if !node.children.is_empty() {
            self.flow.add(node.clone(), true);
        }
    }

    /// Lowers `return`, `throw`, `break`, `continue` and `yield`; false for another statement.
    fn jump(&mut self, node: &SyntaxNode, kind: &str) -> bool {
        match kind {
            "return_statement" => {
                self.flow.add(node.clone(), true);
                self.flow.tries().return_from();
            }
            "throw_statement" => {
                self.flow.add(node.clone(), true);
                self.flow.tries().throw_out();
            }
            "break_statement" => {
                self.flow.add(node.clone(), false);
                self.flow.jumps().break_to(None);
            }
            "continue_statement" => {
                self.flow.add(node.clone(), false);
                self.flow.jumps().continue_to(None);
            }
            "yield_statement" if has_token(node, "break") => {
                self.flow.add(node.clone(), false);
                self.flow.tries().return_from();
            }
            "yield_statement" => self.flow.add(node.clone(), true),
            _ => return false,
        }
        true
    }

    fn add_child(&mut self, node: &SyntaxNode, kind: &str) {
        if let Some(found) = child(node, kind) {
            self.flow.add(found.clone(), true);
        }
    }
}

/// Lowering loops.
impl BodyLowering {
    fn while_statement(&mut self, node: &SyntaxNode) {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.condition(node);
        self.flow.branch(body, after);
        self.flow.move_to(body);
        self.loop_body(node, after, header);
        self.flow.move_to(after);
    }

    fn do_statement(&mut self, node: &SyntaxNode) {
        let start = self.flow.new_block();
        let test = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), start, FlowEdgeKind::Normal);
        self.flow.move_to(start);
        self.loop_body(node, after, test);
        self.flow.move_to(test);
        self.condition(node);
        self.flow.branch(start, after);
        self.flow.move_to(after);
    }

    fn for_statement(&mut self, node: &SyntaxNode) {
        self.add_child(node, "for_initializer");
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let iterate = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.add_child(node, "for_condition");
        self.flow.branch(body, after);
        self.flow.move_to(body);
        self.loop_body(node, after, iterate);
        self.flow.move_to(iterate);
        self.add_child(node, "for_iterator");
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(after);
    }

    fn foreach_statement(&mut self, node: &SyntaxNode) {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.add_child(node, "expression");
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.flow.branch(body, after);
        self.flow.move_to(body);
        self.loop_body(node, after, header);
        self.flow.move_to(after);
    }

    /// Lowers a loop body: `break` leaves to `after`, `continue` to the test.
    fn loop_body(&mut self, node: &SyntaxNode, after: usize, test: usize) {
        self.flow.jumps().push_loop(None, after, test);
        for body in bodies(node) {
            self.statement(body);
        }
        self.flow.jumps().pop_frame();
        self.flow.edge(self.flow.current(), test, FlowEdgeKind::Normal);
    }
}

/// Lowering branches, guards and handlers.
impl BodyLowering {
    fn guarded(&mut self, node: &SyntaxNode) {
        let bodies = bodies(node);
        for c in &node.children {
            let is_body = bodies.iter().any(|b| std::ptr::eq(*b, c));
            if !is_body && !c.children.is_empty() {
                self.flow.add(c.clone(), true);
            }
        }
        for body in bodies {
            self.statement(body);
        }
    }

    /// Adds the condition of an `if`, `while` or `do` as a step.
    fn condition(&mut self, node: &SyntaxNode) {
        if let Some(found) = child(node, "boolean_expression") {
            self.flow.add(found.clone(), true);
        }
    }

    fn if_statement(&mut self, node: &SyntaxNode) {
        let then = self.flow.new_block();
        let otherwise = self.flow.new_block();
        let after = self.flow.new_block();
        self.condition(node);
        self.flow.branch(then, otherwise);
        let bodies: Vec<&SyntaxNode> = children(node, "embedded_statement").collect();
        self.flow.move_to(then);
        if let Some(first) = bodies.first() {
            self.statement(first);
        }
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(otherwise);
        if let Some(second) = bodies.get(1) {
            self.statement(second);
        }
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(after);
    }

    fn switch_statement(&mut self, node: &SyntaxNode) {
        self.add_child(node, "selector_expression");
        let test = self.flow.current();
        let after = self.flow.new_block();
        let sections: Vec<&SyntaxNode> = child(node, "switch_block")
            .map(|block| children(block, "switch_section").collect())
            .unwrap_or_default();
        self.flow.jumps().push_switch(after);
        let mut exhaustive = false;
        for section in sections {
            exhaustive |= children(section, "switch_label").any(|l| has_token(l, "default"));
            let entry = self.flow.new_block();
            self.flow.edge(test, entry, FlowEdgeKind::True);
            self.flow.move_to(entry);
            for label in children(section, "switch_label") {
                self.flow.add(label.clone(), false);
            }
            if let Some(list) = child(section, "statement_list") {
                self.statement(list);
            }
            self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.jumps().pop_frame();
        if !exhaustive {
            self.flow.edge(test, after, FlowEdgeKind::False);
        }
        self.flow.move_to(after);
    }

    fn try_statement(&mut self, node: &SyntaxNode) {
        let catches: Vec<&SyntaxNode> = child(node, "catch_clauses")
            .map(|c| c.children.iter().filter(|c| !c.children.is_empty()).collect())
            .unwrap_or_default();
        let cleanup = child(node, "finally_clause");
        self.flow.tries().push_try(!catches.is_empty(), cleanup.is_some());
        if let Some(block) = child(node, "block") {
            self.statement(block);
        }
        self.flow.tries().end_try_body();
        for handler in catches {
            self.flow.tries().begin_catch();
            if let Some(block) = child(handler, "block") {
                self.statement(block);
            }
            self.flow.tries().end_catch();
        }
        self.flow.tries().begin_finally();
        if let Some(block) = cleanup.and_then(|c| child(c, "block")) {
            self.statement(block);
        }
        self.flow.tries().pop_try();
    }
}

/// The embedded statements and blocks of a statement, in source order.
fn bodies(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|c| c.kind == "embedded_statement" || c.kind == "block")
        .collect()
}
