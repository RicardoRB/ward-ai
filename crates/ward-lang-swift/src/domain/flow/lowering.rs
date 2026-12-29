//! Lowers the statements of one Swift body into a control-flow graph, as `SwiftBodyLowering`,
//! `SwiftConditions` and `SwiftJumpLowering` do. A nested function or type is a body of its own,
//! and a `defer` block or a compiler directive adds no step.

use super::syntax::{OTHER_BODIES, child, children, statements, step, text};
use ward_analysis_api::domain::ir::{
    ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode, VariableAccess, VariableAccesses,
};

const CODE_BLOCK: &str = "code_block";
const CONDITION_LIST: &str = "condition_list";
/// The annotation of every parameter that is not a request (the entry `name = "#parameter"` of a
/// taint specification reads it).
const ANY: &str = "#parameter";
/// The names of the request and response objects of a handler, which are not values of the caller.
const NOT_INPUT: [&str; 4] = ["req", "request", "res", "response"];

/// The lowering of one body.
pub struct BodyLowering {
    pub(super) flow: ControlFlowBuilder,
}

impl BodyLowering {
    /// Starts the lowering of one body with its accesses and sites.
    pub fn new(accesses: Box<dyn VariableAccesses>, sites: Box<dyn FlowSites>) -> Self {
        Self { flow: ControlFlowBuilder::with(accesses, sites) }
    }

    /// Lowers `block` into the graph named `name`; `entry` holds the parameter accesses.
    pub fn lower(mut self, name: &str, entry: Vec<VariableAccess>, block: &SyntaxNode, span: Span) -> Option<ControlFlowGraph> {
        let sites = entry.iter().filter(|access| !NOT_INPUT.contains(&access.name.as_str())).map(parameter_site).collect();
        self.flow.record(entry, sites);
        self.statements(Some(block));
        self.flow.build(name, span).ok()
    }

    pub(super) fn statements(&mut self, block: Option<&SyntaxNode>) {
        for statement in statements(block) {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &SyntaxNode) {
        let Some(inner) = statement.children.first() else { return };
        let first = inner.children.first();
        match (inner.kind.as_str(), first) {
            ("branch_statement", Some(branch)) => self.branch(branch),
            ("loop_statement", Some(found)) => self.looping(found, None),
            ("labeled_statement", _) => self.labeled(inner),
            ("control_transfer_statement", Some(transfer)) => self.transfer(transfer),
            ("do_statement", _) => self.do_statement(inner),
            ("declaration", _) => {
                if !inner.children.iter().any(|c| OTHER_BODIES.contains(&c.kind.as_str())) {
                    step(&mut self.flow, inner);
                }
            }
            ("expression", _) => step(&mut self.flow, inner),
            _ => {}
        }
    }

    fn labeled(&mut self, node: &SyntaxNode) {
        let label = child(node, "statement_label").map(text).unwrap_or_default();
        let name = label.strip_suffix(':').unwrap_or(&label).to_owned();
        let Some(inner) = node.children.get(1) else { return };
        match inner.kind.as_str() {
            "loop_statement" => {
                if let Some(found) = inner.children.first() {
                    self.looping(found, Some(&name));
                }
            }
            "if_statement" => self.if_statement(inner),
            "switch_statement" => self.switch_statement(inner),
            _ => self.do_statement(inner),
        }
    }

    fn branch(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "if_statement" => self.if_statement(node),
            "guard_statement" => self.guard_statement(node),
            _ => self.switch_statement(node),
        }
    }

    /// Adds each condition as a step: control goes on while it holds, else to `otherwise`.
    pub(super) fn conditions(&mut self, list: Option<&SyntaxNode>, otherwise: usize) {
        for condition in list.into_iter().flat_map(|list| children(list, "condition")) {
            step(&mut self.flow, condition);
            let pass = self.flow.new_block();
            self.flow.branch(pass, otherwise);
            self.flow.move_to(pass);
        }
    }

    fn if_statement(&mut self, node: &SyntaxNode) {
        let after = self.flow.new_block();
        let otherwise = self.flow.new_block();
        self.conditions(child(node, CONDITION_LIST), otherwise);
        self.statements(child(node, CODE_BLOCK));
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(otherwise);
        if let Some(clause) = child(node, "else_clause") {
            match child(clause, "if_statement") {
                Some(chained) => self.if_statement(chained),
                None => self.statements(child(clause, CODE_BLOCK)),
            }
        }
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(after);
    }

    fn guard_statement(&mut self, node: &SyntaxNode) {
        let fail = self.flow.new_block();
        self.conditions(child(node, CONDITION_LIST), fail);
        let pass = self.flow.current();
        self.flow.move_to(fail);
        self.statements(child(node, CODE_BLOCK));
        self.flow.move_to(pass);
    }

    fn transfer(&mut self, node: &SyntaxNode) {
        let label = child(node, "label_name").map(text);
        match node.kind.as_str() {
            "return_statement" => {
                step(&mut self.flow, node);
                self.flow.tries().return_from();
            }
            "throw_statement" => {
                self.flow.add(node.clone(), true);
                self.flow.tries().throw_out();
            }
            "break_statement" => {
                self.flow.add(node.clone(), false);
                self.flow.jumps().break_to(label.as_deref());
            }
            "continue_statement" => {
                self.flow.add(node.clone(), false);
                self.flow.jumps().continue_to(label.as_deref());
            }
            _ => self.flow.add(node.clone(), false),
        }
    }
}

fn parameter_site(access: &VariableAccess) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Parameter,
        name: access.name.clone(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: vec![ANY.to_owned()].into(),
        arguments: Default::default(),
        span: access.span,
    }
}
