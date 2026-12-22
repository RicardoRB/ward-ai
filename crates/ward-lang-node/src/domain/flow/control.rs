//! Lowers the compound statements, as `NodeIfs`, `NodeLoops`, `NodeForHeaders`, `NodeSwitches` and
//! `NodeTries` do: `if`, the loops, `switch`, labelled statements and `try`.

use super::lowering::{Failure, Lowered, Lowering};
use super::syntax::may_throw;
use crate::domain::syntax::{all_of, always_holds, first_of, parts, text};
use ward_analysis_api::domain::ir::{ControlFlowBuilder, FlowEdgeKind, SyntaxNode};
use ward_analysis_engine::domain::flow::branches::{BranchLowering, LoopBlocks, LoopLowering, loop_body, stepped_loop};

/// Where the condition and the body sit among the children of `if (condition) body` and `while (condition) body`.
const CONDITION_AT: usize = 2;
const BODY_AT: usize = 4;

/// The children of an `if` statement without `else`; the body of its `else` comes after them.
const IF_WITHOUT_ELSE_PARTS: usize = 5;
const ELSE_BODY_AT: usize = 6;

/// Where the condition sits among the children of `do body while (condition)`.
const DO_CONDITION_AT: usize = 4;

/// The clauses of a `for` header: the initializer, the test and the update.
const FOR_CLAUSES: usize = 3;

impl Lowering {
    pub(super) fn if_statement(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let (condition, body) = (part(inner, CONDITION_AT)?, part(inner, BODY_AT)?);
        let then_block = self.flow.new_block();
        let after = self.flow.new_block();
        let has_else = inner.len() > IF_WITHOUT_ELSE_PARTS;
        let else_block = if has_else {
            self.flow.new_block()
        } else {
            after
        };
        self.condition(condition, then_block, else_block);
        self.flow.move_to(then_block);
        self.guards
            .inside(condition, &mut self.flow, &self.accesses.scopes);
        self.marks.enter(condition);
        let lowered = self.statement(body, None);
        self.marks.leave();
        lowered?;
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        if has_else {
            self.flow.move_to(else_block);
            self.guards.null_checks.otherwise(condition, &mut self.flow);
            self.statement(part(inner, ELSE_BODY_AT)?, None)?;
            self.flow
                .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
        if !has_else {
            self.guards
                .past(condition, body, &mut self.flow, &self.accesses.scopes);
        }
        Ok(())
    }

    pub(super) fn labelled(&mut self, node: &SyntaxNode) -> Lowered {
        let inner = parts(node);
        let name = text(part(&inner, 0)?);
        let statement = part(&inner, 2)?;
        let first = parts(statement).first().map(|first| first.kind.clone());
        if first.as_deref() == Some("iterationStatement") {
            return self.statement(statement, Some(&name));
        }
        let after = self.flow.new_block();
        self.flow.jumps().push_label(&name, after);
        let lowered = self.statement(statement, None);
        self.flow.jumps().pop_frame();
        lowered?;
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(after);
        Ok(())
    }

    pub(super) fn switch_on(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let selector = part(inner, 2)?;
        self.step(selector, may_throw(selector));
        let head = self.flow.current();
        let after = self.flow.new_block();
        self.flow.jumps().push_switch(after);
        let result = self.clauses(head, first_of(inner, "caseBlock"));
        self.flow.jumps().pop_frame();
        let has_default = result?;
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        if !has_default {
            self.flow.edge(head, after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
        Ok(())
    }

    /// Lowers the clauses of a switch; tells whether one is the default.
    fn clauses(&mut self, head: usize, case_block: Option<&SyntaxNode>) -> Result<bool, Failure> {
        let mut has_default = false;
        let mut falls_in = false;
        for clause in case_block.map(clauses_of).unwrap_or_default() {
            let entry = self.flow.new_block();
            self.flow.edge(head, entry, FlowEdgeKind::Normal);
            if falls_in {
                self.flow
                    .edge(self.flow.current(), entry, FlowEdgeKind::Normal);
            }
            self.flow.move_to(entry);
            has_default |= clause.kind == "defaultClause";
            for statement in super::syntax::statements(clause) {
                self.statement(statement, None)?;
            }
            falls_in = true;
        }
        Ok(has_default)
    }

    pub(super) fn try_statement(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let catch_clause = first_of(inner, "catchProduction");
        let finally_clause = first_of(inner, "finallyProduction");
        self.flow
            .tries()
            .push_try(catch_clause.is_some(), finally_clause.is_some());
        self.block_statements(first_of(inner, "block"))?;
        self.flow.tries().end_try_body();
        if let Some(catch_clause) = catch_clause {
            self.flow.tries().begin_catch();
            self.accesses.enter_scope();
            let caught = self.accesses.catch_parameter(catch_parameter(catch_clause));
            self.flow.record(caught, Vec::new());
            let lowered = self.block_statements(first_of(&parts(catch_clause), "block"));
            self.accesses.exit_scope();
            lowered?;
            self.flow.tries().end_catch();
        }
        self.flow.tries().begin_finally();
        if let Some(finally_clause) = finally_clause {
            self.block_statements(first_of(&parts(finally_clause), "block"))?;
        }
        self.flow.tries().pop_try();
        Ok(())
    }
}

/// Lowering loops.
impl Lowering {
    /// Lowers an iteration statement, dispatching on its first keyword.
    pub(super) fn iteration(
        &mut self,
        inner: &[&SyntaxNode],
        label: Option<&str>,
    ) -> Result<bool, Failure> {
        match text(part(inner, 0)?).as_str() {
            "do" => self.do_statement(inner, label).map(|()| true),
            "while" => self.while_statement(inner, label).map(|()| true),
            "for" => self.for_statement(inner, label).map(|()| true),
            _ => Ok(false),
        }
    }

    fn while_statement(&mut self, inner: &[&SyntaxNode], label: Option<&str>) -> Lowered {
        let (condition, body) = (part(inner, CONDITION_AT)?, part(inner, BODY_AT)?);
        let header = self.flow.new_block();
        let body_block = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), header, FlowEdgeKind::Normal);
        self.flow.move_to(header);
        self.loop_condition(condition, body_block, after);
        self.loop_body(label, body, body_block, after, header)
    }

    fn do_statement(&mut self, inner: &[&SyntaxNode], label: Option<&str>) -> Lowered {
        let (body, condition) = (part(inner, 1)?, part(inner, DO_CONDITION_AT)?);
        let body_block = self.flow.new_block();
        let check = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), body_block, FlowEdgeKind::Normal);
        self.flow.move_to(body_block);
        self.flow.jumps().push_loop(label, after, check);
        let lowered = self.statement(body, None);
        self.flow.jumps().pop_frame();
        lowered?;
        self.flow
            .edge(self.flow.current(), check, FlowEdgeKind::Normal);
        self.flow.move_to(check);
        self.loop_condition(condition, body_block, after);
        self.flow.move_to(after);
        Ok(())
    }

    fn for_statement(&mut self, inner: &[&SyntaxNode], label: Option<&str>) -> Lowered {
        let open = inner
            .iter()
            .position(|part| text(part) == "(")
            .ok_or_else(|| "expected (".to_owned())?;
        let body = part(inner, inner.len().wrapping_sub(1))?;
        let end = inner.len().saturating_sub(2).max(open + 1);
        let header = &inner[open + 1..end];
        if is_for_each(header) {
            self.for_each(header, label, body)
        } else {
            self.for_classic(header, label, body)
        }
    }

    fn for_each(
        &mut self,
        header: &[&SyntaxNode],
        label: Option<&str>,
        body: &SyntaxNode,
    ) -> Lowered {
        let iterable = all_of(header, "expressionSequence")
            .last()
            .copied()
            .ok_or_else(|| "expected the iterable of a for-each header".to_owned())?;
        let binding = binding_of(header)?;
        self.step(iterable, may_throw(iterable));
        let header_block = self.flow.new_block();
        let body_block = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), header_block, FlowEdgeKind::Normal);
        self.flow.move_to(header_block);
        self.flow.branch(body_block, after);
        self.flow.move_to(body_block);
        self.step(binding, false);
        let written = self.accesses.loop_binding(binding);
        self.flow.record(written, Vec::new());
        self.loop_body(label, body, body_block, after, header_block)
    }

    fn for_classic(
        &mut self,
        header: &[&SyntaxNode],
        label: Option<&str>,
        body: &SyntaxNode,
    ) -> Lowered {
        let clauses = split_on_semicolons(header)?;
        if let Some(init) = clauses[0].last() {
            self.step(init, may_throw(init));
        }
        let header_block = self.flow.new_block();
        let body_block = self.flow.new_block();
        let step = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow
            .edge(self.flow.current(), header_block, FlowEdgeKind::Normal);
        self.flow.move_to(header_block);
        match clauses[1].last() {
            None => self
                .flow
                .edge(header_block, body_block, FlowEdgeKind::Normal),
            Some(condition) => self.loop_condition(condition, body_block, after),
        }
        let blocks = LoopBlocks {
            body: body_block,
            after,
            continue_to: step,
        };
        stepped_loop(
            self,
            label,
            body,
            blocks,
            (header_block, clauses[2].last().copied()),
        )
    }

    /// The test of a loop. A loop on `true` or `1` is left only by a jump, so it has no edge past itself,
    /// like a `for` without a test.
    fn loop_condition(&mut self, condition: &SyntaxNode, body: usize, after: usize) {
        if always_holds(condition) {
            self.flow.edge(self.flow.current(), body, FlowEdgeKind::Normal);
        } else {
            self.condition(condition, body, after);
        }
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

fn part<'t>(inner: &[&'t SyntaxNode], index: usize) -> Result<&'t SyntaxNode, Failure> {
    inner
        .get(index)
        .copied()
        .ok_or_else(|| format!("expected a part at {index}"))
}

/// Whether a for header is `x in xs` or `x of xs`; `of` is an identifier in TypeScript.
fn is_for_each(header: &[&SyntaxNode]) -> bool {
    header
        .iter()
        .any(|part| matches!(text(part).as_str(), "in" | "of"))
}

fn split_on_semicolons<'h, 't>(
    header: &'h [&'t SyntaxNode],
) -> Result<Vec<&'h [&'t SyntaxNode]>, Failure> {
    let clauses: Vec<&[&SyntaxNode]> = header.split(|part| text(part) == ";").collect();
    if clauses.len() != FOR_CLAUSES {
        return Err("expected three clauses in a for header".to_owned());
    }
    Ok(clauses)
}

fn binding_of<'t>(header: &[&'t SyntaxNode]) -> Result<&'t SyntaxNode, Failure> {
    (1..header.len())
        .find(|&index| matches!(text(header[index]).as_str(), "in" | "of"))
        .map(|index| header[index - 1])
        .ok_or_else(|| "expected in or of in a for-each header".to_owned())
}

fn clauses_of(case_block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in parts(case_block) {
        if part.kind == "caseClauses" {
            found.extend(all_of(&parts(part), "caseClause"));
        } else if matches!(part.kind.as_str(), "caseClause" | "defaultClause") {
            found.push(part);
        }
    }
    found
}

fn catch_parameter(catch_clause: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(catch_clause);
    first_of(&inner, "identifier").or_else(|| first_of(&inner, "assignable"))
}

impl LoopLowering for Lowering {
    type Failure = Failure;

    fn flow(&mut self) -> &mut ControlFlowBuilder {
        &mut self.flow
    }

    fn lower_body(&mut self, body: &SyntaxNode) -> Lowered {
        self.statement(body, None)
    }

    fn lower_update(&mut self, update: &SyntaxNode) {
        self.step(update, may_throw(update));
    }
}
