//! Loops, `switch` and `do`/`catch` of a Swift body, as `SwiftLoopLowering` and
//! `SwiftHandlerLowering` lower them.

use super::lowering::BodyLowering;
use super::syntax::{between, child, step};
use ward_analysis_api::domain::ir::{FlowEdgeKind, SyntaxNode};

const CODE_BLOCK: &str = "code_block";
const EXPRESSION: &str = "expression";

impl BodyLowering {
    pub(super) fn looping(&mut self, node: &SyntaxNode, label: Option<&str>) {
        match node.kind.as_str() {
            "while_statement" => self.while_statement(node, label),
            "repeat_while_statement" => self.repeat_statement(node, label),
            _ => self.for_statement(node, label),
        }
    }

    fn while_statement(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let header = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.conditions(child(node, "condition_list"), after);
        self.loop_body(child(node, CODE_BLOCK), label, after, header);
        self.flow.move_to(after);
    }

    fn repeat_statement(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let start = self.flow.new_block();
        let test = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), start, FlowEdgeKind::Normal);
        self.flow.move_to(start);
        self.loop_body(child(node, CODE_BLOCK), label, after, test);
        self.flow.move_to(test);
        if let Some(condition) = child(node, EXPRESSION) {
            step(&mut self.flow, condition);
        }
        self.flow.branch(start, after);
        self.flow.move_to(after);
    }

    fn for_statement(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.flow.branch(body, after);
        self.flow.move_to(body);
        if let (Some(pattern), Some(iterable)) = (child(node, "pattern"), child(node, EXPRESSION)) {
            let binding = SyntaxNode {
                kind: "for_header".to_owned(),
                span: between(&pattern.span, &iterable.span),
                fields: ward_analysis_api::domain::ir::Fields::default(),
                children: vec![pattern.clone(), iterable.clone()].into(),
            };
            step(&mut self.flow, &binding);
        }
        self.loop_body(child(node, CODE_BLOCK), label, after, header);
        self.flow.move_to(after);
    }

    /// Lowers a loop body: `break` leaves to `after`, `continue` to `test`.
    fn loop_body(&mut self, block: Option<&SyntaxNode>, label: Option<&str>, after: usize, test: usize) {
        self.flow.jumps().push_loop(label, after, test);
        self.statements(block);
        self.flow.jumps().pop_frame();
        self.flow.edge(self.flow.current(), test, FlowEdgeKind::Normal);
    }

    pub(super) fn switch_statement(&mut self, node: &SyntaxNode) {
        if let Some(subject) = child(node, EXPRESSION) {
            step(&mut self.flow, subject);
        }
        let after = self.flow.new_block();
        let test = self.flow.current();
        let mut cases = Vec::new();
        collect(node, "switch_case", "switch_cases", &mut cases);
        self.flow.jumps().push_switch(after);
        let mut exhaustive = false;
        for case in cases {
            let Some(label) = case.children.first() else { continue };
            exhaustive |= label.kind == "default_label";
            let entry = self.flow.new_block();
            self.flow.edge(test, entry, FlowEdgeKind::True);
            self.flow.move_to(entry);
            step(&mut self.flow, label);
            self.statements(child(case, "statements"));
            self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.jumps().pop_frame();
        if !exhaustive {
            self.flow.edge(test, after, FlowEdgeKind::False);
        }
        self.flow.move_to(after);
    }

    pub(super) fn do_statement(&mut self, node: &SyntaxNode) {
        let mut catches = Vec::new();
        collect(node, "catch_clause", "catch_clauses", &mut catches);
        self.flow.tries().push_try(!catches.is_empty(), false);
        self.statements(child(node, CODE_BLOCK));
        self.flow.tries().end_try_body();
        for handler in catches {
            self.flow.tries().begin_catch();
            if let Some(pattern) = child(handler, "pattern") {
                self.flow.add(pattern.clone(), false);
            }
            self.statements(child(handler, CODE_BLOCK));
            self.flow.tries().end_catch();
        }
        self.flow.tries().begin_finally();
        self.flow.tries().pop_try();
    }
}

/// The children of kind `kind`, through nested lists of kind `list`.
fn collect<'a>(node: &'a SyntaxNode, kind: &str, list: &str, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        if c.kind == kind {
            found.push(c);
        } else if c.kind == list {
            collect(c, kind, list, found);
        }
    }
}
