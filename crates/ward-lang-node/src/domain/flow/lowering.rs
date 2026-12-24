//! Lowers the statements of one body into a control-flow graph, as `NodeBodyLowering` and
//! `NodeSteps` do. A nested function is one opaque node; its own body is lowered apart.

use super::accesses::Accesses;
use super::escaping::EscapeTables;
use super::guards::Guards;
use super::imports::NodeImports;
use super::marks::ReturnMarks;
use super::never::NeverCalls;
use super::params::parameter_sites;
use super::sites::SiteWalk;
use super::syntax::{may_throw, statements, suspends};
use super::types::NodeTypes;
use crate::domain::syntax::{parts, text};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, Span, SyntaxNode,
};

/// Why a body could not be lowered.
pub(super) type Failure = String;

/// The result of lowering one construct.
pub(super) type Lowered = Result<(), Failure>;

const DECLARATIONS: [&str; 12] = [
    "functionDeclaration",
    "generatorFunctionDeclaration",
    "arrowFunctionDeclaration",
    "classDeclaration",
    "interfaceDeclaration",
    "typeAliasDeclaration",
    "enumDeclaration",
    "abstractDeclaration",
    "namespaceDeclaration",
    "importStatement",
    "importEqualsDeclaration",
    "exportStatement",
];
const PLAIN: [&str; 3] = ["yieldStatement", "debuggerStatement", "withStatement"];

/// What the lowering of every body of a file reads from the whole file.
#[derive(Clone)]
pub(super) struct FileFacts {
    pub(super) imports: Arc<NodeImports>,
    pub(super) tables: HashSet<String>,
    pub(super) collections: HashSet<String>,
    pub(super) maps: HashSet<String>,
    pub(super) caches: HashMap<String, Vec<i64>>,
    pub(super) never: Arc<NeverCalls>,
    pub(super) rewritten: Arc<[(Span, String)]>,
    pub(super) escapes: Arc<EscapeTables>,
}

/// The lowering of one body.
pub(super) struct Lowering {
    pub(super) flow: ControlFlowBuilder,
    pub(super) accesses: Accesses,
    pub(super) types: NodeTypes,
    pub(super) guards: Guards,
    pub(super) marks: ReturnMarks,
    imports: Arc<NodeImports>,
    never: Arc<NeverCalls>,
    escapes: Arc<EscapeTables>,
}

impl Lowering {
    /// Starts the lowering of one body of a file with `facts`.
    pub(super) fn new(facts: &FileFacts) -> Self {
        let mut types = NodeTypes::new(Arc::clone(&facts.imports), Arc::clone(&facts.rewritten));
        types.declare_maps(&facts.maps);
        Self {
            flow: ControlFlowBuilder::new(),
            accesses: Accesses::new(),
            types,
            guards: Guards::new(facts.tables.clone()),
            marks: ReturnMarks::new(facts.collections.clone(), facts.caches.clone()),
            imports: Arc::clone(&facts.imports),
            never: Arc::clone(&facts.never),
            escapes: Arc::clone(&facts.escapes),
        }
    }

    /// Lowers a body made of statements.
    pub(super) fn lower_statements(
        mut self,
        body: &str,
        function: Option<&SyntaxNode>,
        all: &[&SyntaxNode],
        span: Span,
    ) -> Result<ControlFlowGraph, Failure> {
        let entries = self.accesses.parameters(function);
        let sites = parameter_sites(function, &mut self.types);
        self.marks.entry(&mut self.flow, entries, sites);
        for statement in all {
            self.statement(statement, None)?;
        }
        self.marks.finish(function, &mut self.flow);
        self.flow
            .build(body, span)
            .map_err(|error| error.to_string())
    }

    /// Lowers an arrow function whose body is one expression, as the `return` it stands for.
    pub(super) fn lower_expression(
        mut self,
        body: &str,
        function: &SyntaxNode,
        expression: &SyntaxNode,
        span: Span,
    ) -> Result<ControlFlowGraph, Failure> {
        let entries = self.accesses.parameters(Some(function));
        let sites = parameter_sites(Some(function), &mut self.types);
        self.flow.record(entries, sites);
        self.return_value(expression);
        self.flow
            .build(body, span)
            .map_err(|error| error.to_string())
    }

    /// Lowers one statement.
    pub(super) fn statement(&mut self, node: &SyntaxNode, label: Option<&str>) -> Lowered {
        let Some(part) = parts(node).first().copied() else {
            return Err(format!("unsupported statement {}", node.kind));
        };
        if self.compound(part, label)? || self.jump(part) || self.simple(part) {
            return Ok(());
        }
        Err(format!("unsupported statement {}", part.kind))
    }

    /// Lowers the statements of a block, in a scope of their own.
    pub(super) fn block_statements(&mut self, block: Option<&SyntaxNode>) -> Lowered {
        self.accesses.enter_scope();
        let result = block.map_or(Ok(()), |block| {
            statements(block)
                .into_iter()
                .try_for_each(|statement| self.statement(statement, None))
        });
        self.accesses.exit_scope();
        result
    }

    fn compound(&mut self, part: &SyntaxNode, label: Option<&str>) -> Result<bool, Failure> {
        match part.kind.as_str() {
            "block" => self.block_statements(Some(part)).map(|()| true),
            "ifStatement" => self.if_statement(&parts(part)).map(|()| true),
            "iterationStatement" => {
                self.accesses.enter_scope();
                let lowered = self.iteration(&parts(part), label);
                self.accesses.exit_scope();
                lowered
            }
            "tryStatement" => self.try_statement(&parts(part)).map(|()| true),
            "switchStatement" => self.switch_on(&parts(part)).map(|()| true),
            "labelledStatement" => self.labelled(part).map(|()| true),
            "expressionStatement" => {
                self.expression_statement(part);
                Ok(true)
            }
            "variableStatement" | "usingDeclaration" => {
                self.declaration(part);
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// Lowering single statements.
impl Lowering {
    fn declaration(&mut self, part: &SyntaxNode) {
        self.variable_statement(part);
        if part.kind == "variableStatement" {
            self.guards
                .declared(part, &mut self.flow, &self.accesses.scopes);
        }
    }

    fn jump(&mut self, part: &SyntaxNode) -> bool {
        match part.kind.as_str() {
            "returnStatement" => {
                self.marks.returned(part);
                self.return_statement(part);
            }
            "throwStatement" => {
                self.step(part, true);
                self.flow.tries().throw_out();
            }
            "breakStatement" => {
                self.step(part, false);
                self.flow.jumps().break_to(jump_label(part).as_deref());
            }
            "continueStatement" => {
                self.step(part, false);
                self.flow.jumps().continue_to(jump_label(part).as_deref());
            }
            _ => return false,
        }
        true
    }

    fn simple(&mut self, part: &SyntaxNode) -> bool {
        if DECLARATIONS.contains(&part.kind.as_str()) {
            self.step(part, false);
            return true;
        }
        if PLAIN.contains(&part.kind.as_str()) {
            self.step(part, may_throw(part));
            return true;
        }
        part.kind == "emptyStatement_"
    }

    fn expression_statement(&mut self, part: &SyntaxNode) {
        if self.never.is_never_call(part, &self.imports) {
            self.step(part, true);
            self.flow.tries().throw_out();
            return;
        }
        self.guards.null_checks.assigned(&text(part));
        if let Some(expression) = parts(part).first().copied() {
            self.value_statement(part, expression, false);
        }
    }

    /// Adds a statement or condition node, with its accesses and sites. An `await` ends its block
    /// with a normal edge to the next one.
    pub(super) fn step(&mut self, node: &SyntaxNode, throws: bool) {
        let found = self.accesses.of(node);
        let sites = SiteWalk::of(node, &mut self.types, &self.accesses.skipped, &self.escapes);
        self.flow.record(found, sites);
        self.flow.add(node.clone(), throws);
        if suspends(node) {
            let next = self.flow.new_block();
            self.flow
                .edge(self.flow.current(), next, FlowEdgeKind::Normal);
            self.flow.move_to(next);
        }
    }
}

fn jump_label(part: &SyntaxNode) -> Option<String> {
    crate::domain::syntax::first_of(&parts(part), "identifier").map(text)
}
