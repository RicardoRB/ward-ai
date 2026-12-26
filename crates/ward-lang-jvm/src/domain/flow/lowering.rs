//! Lowers one Java body to a control-flow graph, statement by statement.

use super::accesses::{Accesses, SharedAccesses};
use super::guards::{Guards, mark};
use ward_analysis_engine::domain::flow::branches::BranchLowering;
use super::syntax::{all_of, may_throw, parts, text, unwrap};
use std::rc::Rc;
use ward_analysis_api::domain::ir::{
    ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, FlowSite, FlowSites, Span, SyntaxNode,
};

/// The result of lowering a piece of a body: the reason it is not supported.
pub(super) type Lowered = Result<(), String>;

const CONDITION_INDEX: usize = 2;
const BODY_INDEX: usize = 4;
const ELSE_BODY_INDEX: usize = 6;
const PARTS_WITHOUT_ELSE: usize = 5;
const LOOPS: [&str; 3] = ["for", "while", "do"];

/// Lowers a body: the builder, the accesses of its locals and the sites of its nodes.
pub(super) struct BodyLowering {
    pub(super) flow: ControlFlowBuilder,
    pub(super) accesses: Rc<Accesses>,
    sites: Rc<dyn FlowSites>,
    pub(super) guards: Rc<Guards>,
}

struct SharedSites(Rc<dyn FlowSites>);

impl FlowSites for SharedSites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        self.0.of(node)
    }
}

fn unsupported(node: &SyntaxNode) -> String {
    format!("unsupported statement {}", node.kind)
}

/// Entry points and blocks.
impl BodyLowering {
    pub(super) fn new(accesses: Rc<Accesses>, sites: Rc<dyn FlowSites>, guards: Rc<Guards>) -> Self {
        let flow = ControlFlowBuilder::with(
            Box::new(SharedAccesses(Rc::clone(&accesses))),
            Box::new(SharedSites(Rc::clone(&sites))),
        );
        Self {
            flow,
            accesses,
            sites,
            guards,
        }
    }

    /// The graph of `node`, a block or a single expression, with `parameters` declared first.
    pub(super) fn lower(
        mut self,
        body: &str,
        parameters: Option<&SyntaxNode>,
        node: &SyntaxNode,
        span: Span,
    ) -> Result<ControlFlowGraph, String> {
        let recorded = parameters.map_or_else(Vec::new, |p| self.sites.of(p));
        self.flow
            .record(self.accesses.parameters(parameters), recorded);
        if node.kind == "block" {
            self.block_statements(node)?;
        } else {
            self.emit_value(node);
        }
        self.flow
            .build(body, span)
            .map_err(|error| error.to_string())
    }

    pub(super) fn block_statements(&mut self, block: &SyntaxNode) -> Lowered {
        self.accesses.enter_scope();
        let result = all_of(&parts(block), "blockStatement")
            .into_iter()
            .try_for_each(|s| self.block_statement(s));
        self.accesses.exit_scope();
        result
    }

    pub(super) fn block_statement(&mut self, node: &SyntaxNode) -> Lowered {
        let inner = parts(node);
        let first = inner.first().copied().ok_or_else(|| unsupported(node))?;
        match first.kind.as_str() {
            "localVariableDeclaration" => self.flow.add(first.clone(), may_throw(first)),
            "localTypeDeclaration" => self.flow.add(first.clone(), false),
            "statement" => return self.statement(first, None),
            _ => return Err(unsupported(first)),
        }
        Ok(())
    }

    pub(super) fn statement(&mut self, node: &SyntaxNode, label: Option<&str>) -> Lowered {
        let inner = parts(node);
        let first = inner.first().copied().ok_or_else(|| unsupported(node))?;
        match first.kind.as_str() {
            "block" => self.block_statements(first),
            "identifier" => self.labelled(
                &text(first),
                inner
                    .get(CONDITION_INDEX)
                    .copied()
                    .ok_or_else(|| unsupported(node))?,
            ),
            "expression" | "switchExpression" => self.expression_statement(node, first),
            _ => {
                let keyword = text(first);
                if self.compound(&keyword, &inner, label)? || self.jump(node, &keyword, &inner) {
                    Ok(())
                } else {
                    Err(unsupported(node))
                }
            }
        }
    }

    fn compound(
        &mut self,
        keyword: &str,
        inner: &[&SyntaxNode],
        label: Option<&str>,
    ) -> Result<bool, String> {
        match keyword {
            "if" => self.if_statement(inner).map(|()| true),
            "for" => {
                self.accesses.enter_scope();
                let lowered = self.for_statement(inner, label);
                self.accesses.exit_scope();
                lowered.map(|()| true)
            }
            "while" => self.while_statement(inner, label).map(|()| true),
            "do" => self.do_statement(inner, label).map(|()| true),
            "try" => {
                self.accesses.enter_scope();
                let lowered = self.try_statement(inner);
                self.accesses.exit_scope();
                lowered.map(|()| true)
            }
            "switch" => self.switch_on(inner).map(|()| true),
            "synchronized" => self.synchronized_statement(inner).map(|()| true),
            _ => Ok(false),
        }
    }
}

/// Specific statements and the facts they record.
impl BodyLowering {
    fn jump(&mut self, node: &SyntaxNode, keyword: &str, inner: &[&SyntaxNode]) -> bool {
        match keyword {
            "return" => self.return_statement(node, inner),
            "throw" => self.throw_statement(node),
            "break" => self.break_statement(node, inner),
            "continue" => self.continue_statement(node, inner),
            "yield" => self.yield_statement(node),
            "assert" => self.plain_statement(node),
            ";" => {}
            _ => return false,
        }
        true
    }

    fn labelled(&mut self, name: &str, inner: &SyntaxNode) -> Lowered {
        let first = parts(inner)
            .first()
            .copied()
            .ok_or_else(|| unsupported(inner))?;
        if LOOPS.contains(&text(first).as_str()) {
            return self.statement(inner, Some(name));
        }
        let after = self.flow.new_block();
        self.flow.jumps().push_label(name, after);
        let lowered = self.statement(inner, None);
        self.flow.jumps().pop_frame();
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(after);
        lowered
    }

    fn expression_statement(&mut self, statement: &SyntaxNode, expression: &SyntaxNode) -> Lowered {
        let value = unwrap(expression);
        if value.kind == "switchExpression" {
            self.switch_on(&parts(value))
        } else {
            self.value_statement(statement, expression, false);
            Ok(())
        }
    }

    fn if_statement(&mut self, inner: &[&SyntaxNode]) -> Lowered {
        let then_block = self.flow.new_block();
        let after = self.flow.new_block();
        let has_else = inner.len() > PARTS_WITHOUT_ELSE;
        let else_block = if has_else {
            self.flow.new_block()
        } else {
            after
        };
        self.condition(inner[CONDITION_INDEX], then_block, else_block);
        self.flow.move_to(then_block);
        self.record_fixed(inner[CONDITION_INDEX], true);
        self.statement(inner[BODY_INDEX], None)?;
        self.flow
            .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        if has_else {
            self.flow.move_to(else_block);
            self.record_fixed(inner[CONDITION_INDEX], false);
            self.statement(inner[ELSE_BODY_INDEX], None)?;
            self.flow
                .edge(self.flow.current(), after, FlowEdgeKind::Normal);
        }
        self.flow.move_to(after);
        if !has_else {
            self.record_guard(inner);
        }
        Ok(())
    }

    /// Writes clean the value that `condition` fixes to constants when it evaluates to `when`, at
    /// the start of the branch that it leads to.
    pub(super) fn record_fixed(&mut self, condition: &SyntaxNode, when: bool) {
        let local = |name: &str| self.accesses.is_local(name);
        let Some(name) = self.guards.fixed(condition, when, &local).filter(|n| local(n)) else {
            return;
        };
        let clean = self.accesses.clean(&name, condition.span);
        self.flow.record(clean, Vec::new());
    }

    fn record_guard(&mut self, inner: &[&SyntaxNode]) {
        let local = |name: &str| self.accesses.is_local(name);
        let Some(name) = self
            .guards
            .guarded(inner[CONDITION_INDEX], inner[BODY_INDEX], &local)
        else {
            return;
        };
        let span = inner[CONDITION_INDEX].span;
        let clean = self.accesses.clean(&name, span);
        let marks = mark(&clean, &name, span);
        self.flow.record(clean, marks);
    }
}
