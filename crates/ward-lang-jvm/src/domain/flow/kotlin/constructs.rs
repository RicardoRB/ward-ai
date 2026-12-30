//! The Kotlin control constructs: `if`, `when`, `try`, the loops and the short-circuit operators.

use super::accesses::catch_parameter;
use super::equality::{fixed, of_when_entry};
use super::lowering::Lowering;
use super::syntax::{between, child, children, has_token, may_throw, node, parts, token_text};
use super::view::Carried;
use ward_analysis_api::domain::ir::{FlowEdgeKind, SyntaxNode};

/// Conditional constructs.
/// The subject of a `when`. A subject that declares a variable lets no branch fix a name.
#[derive(Clone, Copy)]
enum WhenSubject<'n> {
    Declared,
    Absent,
    Value(&'n SyntaxNode),
}

impl Lowering {
    pub(super) fn construct(&mut self, construct: &SyntaxNode, label: Option<&str>, result: Option<&Carried>) {
        match construct.kind.as_str() {
            "ifExpression" => self.if_statement(construct, result),
            "whenExpression" => self.when_statement(construct, result),
            "tryExpression" => self.try_statement(construct, result),
            "conjunction" | "disjunction" | "elvisExpression" => self.short_circuit(construct, result),
            "whileExpression" => self.while_loop(construct, label),
            "doWhileExpression" => self.do_while_loop(construct, label),
            "forExpression" => self.for_loop(construct, label),
            _ => self.value(construct, may_throw(construct), result),
        }
    }

    fn condition(&mut self, condition: Option<&SyntaxNode>) {
        if let Some(condition) = condition {
            self.expression(condition, may_throw(condition));
        }
    }

    fn if_statement(&mut self, node: &SyntaxNode, result: Option<&Carried>) {
        let condition = child(node, "expression");
        let mut then_body = None;
        let mut else_body = None;
        let mut has_else = false;
        for part in parts(node) {
            if token_text(part) == "else" {
                has_else = true;
            } else if part.kind == "controlStructureBody" {
                if has_else {
                    else_body = Some(part);
                } else {
                    then_body = Some(part);
                }
            }
        }
        let then_block = self.flow.new_block();
        let after = self.flow.new_block();
        let else_block = if has_else { self.flow.new_block() } else { after };
        self.condition(condition);
        self.flow.branch(then_block, else_block);
        self.flow.move_to(then_block);
        self.record_fixed(condition, condition.and_then(|c| fixed(c, true)), then_body);
        self.run(then_body, result);
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        if has_else {
            self.flow.move_to(else_block);
            self.record_fixed(condition, condition.and_then(|c| fixed(c, false)), else_body);
            self.run(else_body, result);
            self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
        if let (false, Some(then_body), Some(condition)) = (has_else, then_body, condition)
            && let Some(guard) = self.guards.of_if(condition, then_body)
        {
            let clean = self.accesses.clean(&guard.name, condition.span, node.span);
            if guard.equality {
                self.remember(&clean, condition.span, self.rest_after(node.span));
            }
            self.record_guard(clean, &guard.name, node.span);
        }
    }

    /// Writes `name` clean at the start of a branch that `condition` leads to only when the name
    /// equals a literal.
    fn record_fixed(&mut self, condition: Option<&SyntaxNode>, name: Option<String>, body: Option<&SyntaxNode>) {
        if let (Some(condition), Some(name)) = (condition, name) {
            let clean = self.accesses.clean(&name, condition.span, condition.span);
            if let Some(body) = body {
                self.remember(&clean, condition.span, body.span.start_offset()..body.span.end_offset());
            }
            self.flow.record(clean, Vec::new());
        }
    }

    fn when_statement(&mut self, node: &SyntaxNode, result: Option<&Carried>) {
        self.condition(child(node, "expression"));
        let subject = match child(node, "expression") {
            Some(subject) => WhenSubject::Value(subject),
            None if has_token(node, "(") => WhenSubject::Declared,
            None => WhenSubject::Absent,
        };
        let after = self.flow.new_block();
        let mut closed = false;
        for entry in children(node, "whenEntry") {
            if has_token(entry, "else") {
                let then = self.flow.new_block();
                self.flow.edge(self.flow.current(), then, FlowEdgeKind::Normal);
                self.flow.move_to(then);
                self.run(child(entry, "controlStructureBody"), result);
                self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
                closed = true;
                break;
            }
            self.when_entry(subject, entry, after, result);
        }
        if !closed {
            self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
    }

    fn when_entry(&mut self, subject: WhenSubject<'_>, entry: &SyntaxNode, after: usize, result: Option<&Carried>) {
        for test in parts(entry) {
            if test.kind == "whenCondition" || test.kind == "whenGuard" {
                self.expression(test, may_throw(test));
            }
        }
        let then = self.flow.new_block();
        let next = self.flow.new_block();
        self.flow.branch(then, next);
        self.flow.move_to(then);
        let conditions = children(entry, "whenCondition");
        // The name the branch fixes, and the node that reads it: the subject, or else a condition.
        let (name, read) = match subject {
            WhenSubject::Declared => (None, None),
            WhenSubject::Absent => (of_when_entry(None, &conditions), conditions.first().copied()),
            WhenSubject::Value(value) => (of_when_entry(Some(value), &conditions), Some(value)),
        };
        self.record_fixed(read, name, child(entry, "controlStructureBody"));
        self.run(child(entry, "controlStructureBody"), result);
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(next);
    }

    fn short_circuit(&mut self, node: &SyntaxNode, result: Option<&Carried>) {
        let operands: Vec<&SyntaxNode> = parts(node).into_iter().filter(|part| !part.children.is_empty()).collect();
        let stops_on_true = node.kind == "disjunction";
        let join = self.flow.new_block();
        for (index, operand) in operands.iter().enumerate() {
            self.statement(operand, result);
            if index + 1 < operands.len() {
                let next = self.flow.new_block();
                if stops_on_true {
                    self.flow.branch(join, next);
                } else {
                    self.flow.branch(next, join);
                }
                self.flow.move_to(next);
            }
        }
        self.flow.edge(self.flow.current(), join, FlowEdgeKind::Normal);
        self.flow.move_to(join);
    }
}

/// Loops, `run` blocks and `try` statements.
impl Lowering {
    fn run(&mut self, body: Option<&SyntaxNode>, result: Option<&Carried>) {
        if let Some(body) = body {
            self.control_body(body, result);
        }
    }

    fn while_loop(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.condition(child(node, "expression"));
        self.flow.branch(body, after);
        self.loop_body(label, child(node, "controlStructureBody"), (body, after, header));
    }

    fn do_while_loop(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let body = self.flow.new_block();
        let check = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), body, FlowEdgeKind::Normal);
        self.flow.move_to(body);
        self.flow.jumps().push_loop(label, after, check);
        self.run(child(node, "controlStructureBody"), None);
        self.flow.jumps().pop_frame();
        self.flow.edge(self.flow.current(), check, FlowEdgeKind::Normal);
        self.flow.move_to(check);
        self.condition(child(node, "expression"));
        self.flow.branch(body, after);
        self.flow.move_to(after);
    }

    fn for_loop(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let binding = child(node, "variableDeclaration").or_else(|| child(node, "multiVariableDeclaration"));
        let iterable = child(node, "expression");
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.flow.branch(body, after);
        self.flow.move_to(body);
        if let (Some(binding), Some(iterable)) = (binding, iterable) {
            let both = node_of_both(binding, iterable);
            self.expression(&both, may_throw(iterable));
        }
        self.loop_body(label, child(node, "controlStructureBody"), (body, after, header));
    }

    fn loop_body(&mut self, label: Option<&str>, body: Option<&SyntaxNode>, (block, after, next): (usize, usize, usize)) {
        self.flow.jumps().push_loop(label, after, next);
        self.flow.move_to(block);
        self.run(body, None);
        self.flow.jumps().pop_frame();
        self.flow.edge(self.flow.current(), next, FlowEdgeKind::Normal);
        self.flow.move_to(after);
    }

    fn try_statement(&mut self, node: &SyntaxNode, result: Option<&Carried>) {
        let catches = children(node, "catchBlock");
        let finally = child(node, "finallyBlock");
        self.flow.tries().push_try(!catches.is_empty(), finally.is_some());
        if let Some(block) = child(node, "block") {
            self.block(block, result);
        }
        self.flow.tries().end_try_body();
        for clause in catches {
            self.flow.tries().begin_catch();
            let parameter = child(clause, "simpleIdentifier").map(catch_parameter);
            self.flow.record(parameter.into_iter().collect(), Vec::new());
            if let Some(block) = child(clause, "block") {
                self.block(block, result);
            }
            self.flow.tries().end_catch();
        }
        self.flow.tries().begin_finally();
        if let Some(block) = finally.and_then(|clause| child(clause, "block")) {
            self.block(block, None);
        }
        self.flow.tries().pop_try();
    }
}

fn node_of_both(binding: &SyntaxNode, iterable: &SyntaxNode) -> SyntaxNode {
    node("forBinding", between(binding.span, iterable.span), vec![binding.clone(), iterable.clone()])
}
