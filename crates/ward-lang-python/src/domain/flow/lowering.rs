//! Lowers the statements of one body to a control-flow graph.

use super::super::syntax::{children, leaves};
use super::accesses::SharedAccesses;
use super::facts::{FileFacts, is_no_return};
use super::guards::{
    contained_inside, contained_past, exits, fixed_lookup_target, mapped_property_inside,
    membership_fallback, membership_inside, membership_past, path_assignment, relative_to_try,
};
use super::hosts::marks;
use super::literals::bindings;
use super::params::Parameters;
use super::regions::GuardRegions;
use super::sites::Sites;
use super::syntax::may_throw;
use super::validated::SharedValidated;
use std::collections::HashSet;
use ward_analysis_api::domain::error::InvalidArgument;
use ward_analysis_api::domain::ir::{
    AccessKind, ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, Span, SyntaxNode,
};

const DEFINITIONS: [&str; 3] = ["funcdef", "classdef", "decorated"];

/// Lowers one body: its accesses, sites, guards and statements.
pub struct Lowering {
    pub(super) accesses: SharedAccesses,
    pub(super) flow: ControlFlowBuilder,
    pub(super) facts: FileFacts,
    collections: HashSet<String>,
    regions: GuardRegions,
    bound: HashSet<String>,
    /// The names last assigned a resolved path.
    resolved: HashSet<String>,
}

/// Building a lowering and reading what it found.
impl Lowering {
    pub fn new(excluded: HashSet<String>, tracked: bool, facts: &FileFacts) -> Self {
        let accesses = SharedAccesses::new(excluded, tracked);
        let validated = SharedValidated::new(
            facts.imports.clone(),
            facts.module(),
            facts.functions.clone(),
            facts.patterns.clone(),
        );
        let regions = GuardRegions::new(validated.clone());
        let sites = Sites::new(
            facts.imports.clone(),
            validated,
            facts.aliases.clone(),
            facts.collections.clone(),
        );
        let flow = ControlFlowBuilder::with(Box::new(accesses.clone()), Box::new(sites));
        Self {
            accesses,
            flow,
            collections: facts.collections.clone(),
            facts: facts.clone(),
            regions,
            bound: HashSet::new(),
            resolved: HashSet::new(),
        }
    }

    /// Lowers the body `block` of the function `name`.
    pub fn lower(
        mut self,
        name: &str,
        block: &SyntaxNode,
        parameters: &Parameters,
        span: Span,
    ) -> Result<ControlFlowGraph, InvalidArgument> {
        let mut names: HashSet<String> = bindings(block).into_keys().collect();
        names.extend(parameters.accesses.iter().map(|access| access.name.to_string()));
        self.bound = names;
        self.accesses.declare(&parameters.accesses);
        self.flow
            .record(parameters.accesses.clone(), parameters.sites.clone());
        let inputs: Vec<String> = parameters
            .accesses
            .iter()
            .filter(|access| access.kind == AccessKind::Parameter)
            .map(|access| access.name.to_string())
            .collect();
        self.flow.record(Vec::new(), marks(block, &inputs));
        self.statements(block);
        self.flow.build(name, span)
    }

    pub(super) fn clean(&mut self, name: &str, span: Span) {
        // the write of a proof would make a captured or global name a local of this body
        if !self.bound.contains(name) {
            return;
        }
        let clean = self.accesses.clean(name, span);
        if !clean.is_empty() {
            self.flow.record(clean, Vec::new());
        }
    }

    /// The resolved name that a `try` with only `name.relative_to(base)` in its body and handlers
    /// that all exit proves to be inside the base folder.
    pub(super) fn relative_to_proof(&self, body: &SyntaxNode, handlers: &[&SyntaxNode]) -> Option<String> {
        relative_to_try(body, handlers, &self.facts, &self.resolved)
    }
}

/// Lowering the statements of a block.
impl Lowering {
    pub(super) fn statements(&mut self, block: &SyntaxNode) {
        let all = leaves(block);
        let mut entered = 0;
        for (index, leaf) in all.iter().enumerate() {
            self.statement(leaf);
            if self.regions.enter_carried(&all[index + 1..]) {
                entered += 1;
            }
        }
        for _ in 0..entered {
            self.regions.leave();
        }
    }

    fn statement(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "break_stmt" | "continue_stmt" | "return_stmt" | "raise_stmt" => self.jump(node),
            _ if is_no_return(node, &self.facts) => {
                self.simple(node, true);
                self.flow.tries().throw_out();
            }
            _ => self.compound(node),
        }
    }

    fn compound(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "if_stmt" => self.if_statement(node),
            "while_stmt" => self.while_statement(node),
            "for_stmt" => self.for_statement(node),
            "try_stmt" => self.try_statement(node),
            "with_stmt" => self.with_statement(node),
            "match_stmt" => self.match_statement(node),
            kind => {
                self.simple(node, !DEFINITIONS.contains(&kind) && may_throw(node));
                if let Some(name) = fixed_lookup_target(node, &self.collections) {
                    self.clean(&name, after(node.span));
                }
                if let Some((name, resolved)) = path_assignment(node) {
                    if resolved {
                        self.resolved.insert(name);
                    } else {
                        self.resolved.remove(&name);
                    }
                }
            }
        }
    }

    fn jump(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "break_stmt" => {
                self.simple(node, false);
                self.flow.jumps().break_to(None);
            }
            "continue_stmt" => {
                self.simple(node, false);
                self.flow.jumps().continue_to(None);
            }
            "return_stmt" => {
                self.simple(node, may_throw(node));
                self.flow.tries().return_from();
            }
            _ => {
                self.simple(node, true);
                self.flow.tries().throw_out();
            }
        }
    }

    pub(super) fn simple(&mut self, node: &SyntaxNode, throws: bool) {
        self.flow.add(node.clone(), throws);
    }

    fn if_statement(&mut self, node: &SyntaxNode) {
        let conditions = children(node, "namedexpr_test");
        let blocks = children(node, "block");
        let after_block = self.flow.new_block();
        for (index, condition) in conditions.iter().enumerate() {
            self.simple(condition, may_throw(condition));
            let then = self.flow.new_block();
            let next = self.flow.new_block();
            self.flow.branch(then, next);
            self.flow.move_to(then);
            if let Some(name) = membership_inside(condition, &self.collections, &self.bound).or_else(|| mapped_property_inside(condition)) {
                self.clean(&name, condition.span);
            }
            for name in contained_inside(condition, &self.resolved) {
                self.clean(&name, condition.span);
            }
            self.regions.enter_inside(condition, blocks[index]);
            self.statements(blocks[index]);
            self.regions.leave();
            self.flow
                .edge(self.flow.current(), after_block, FlowEdgeKind::Normal);
            self.flow.move_to(next);
        }
        if blocks.len() > conditions.len() {
            let last = conditions[conditions.len() - 1];
            self.regions
                .enter_else(last, blocks[conditions.len()], conditions.len() == 1);
            self.statements(blocks[conditions.len()]);
            self.regions.leave();
        }
        self.flow
            .edge(self.flow.current(), after_block, FlowEdgeKind::Normal);
        self.flow.move_to(after_block);
        if conditions.len() == 1 && blocks.len() == 1 {
            self.carry_guard(node, conditions[0], blocks[0]);
        }
    }

    fn carry_guard(&mut self, node: &SyntaxNode, condition: &SyntaxNode, block: &SyntaxNode) {
        let past = membership_past(condition, block, &self.facts, &self.collections, &self.bound);
        if let Some(name) = past.or_else(|| membership_fallback(condition, block, &self.collections, &self.bound)) {
            self.clean(&name, node.span);
        }
        for name in contained_past(condition, block, &self.facts, &self.resolved) {
            self.clean(&name, node.span);
        }
        if exits(block, &self.facts) {
            self.regions.carry(condition);
        } else {
            self.regions.carry_fallback(condition, block, &self.bound);
        }
    }
}

/// The empty-looking one-column span just after a statement.
fn after(statement: Span) -> Span {
    Span::new(
        statement.end_line(),
        statement.end_column(),
        statement.end_line(),
        statement.end_column() + 1,
        statement.end_offset(),
        statement.end_offset() + 1,
    )
    .unwrap_or(statement)
}
