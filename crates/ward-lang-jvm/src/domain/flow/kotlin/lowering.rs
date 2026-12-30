//! Lowers one Kotlin body to a control-flow graph, statement by statement. A statement whose
//! value holds lambdas or control constructs is split: each part is lowered first, its value is
//! carried in a synthetic variable, and the statement reads those variables.

use super::accesses::{Accesses, SharedAccesses, declarations};
use super::calls::{Split, is_construct, splits};
use super::file_types::FileTypes;
use super::guards::AllowListGuards;
use super::sites::{SharedSites, Sites};
use super::syntax::{child, children, contains, label_of, may_throw, node, parts, start_of, token_text, unwrap};
use super::this_reads::{RECEIVER_FUNCTIONS, THIS};
use super::view::{Carried, View, widened};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{
    AccessKind, ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, FlowSites, Span, SyntaxNode,
    VariableAccess,
};

const LAMBDA_VALUE: [&str; 5] = ["let", "run", "with", "use", "synchronized"];
const RECEIVER_VALUE: [&str; 4] = ["also", "apply", "takeIf", "takeUnless"];
const LEAVING_DECLARATIONS: [&str; 3] = ["functionDeclaration", "classDeclaration", "typeAlias"];

/// A lambda being lowered: where a labelled `return` in it leaves to, and what carries its value.
#[derive(Clone)]
struct Frame {
    callee: String,
    label: String,
    value: Carried,
    after: usize,
}

/// Lowers a body: the builder, the accesses and sites of its nodes and the view they share.
pub(super) struct Lowering {
    pub(super) flow: ControlFlowBuilder,
    pub(super) accesses: Rc<Accesses>,
    sites: Rc<Sites>,
    view: Rc<RefCell<View>>,
    pub(super) guards: AllowListGuards,
    frames: Vec<Frame>,
    held: Vec<Held>,
    /// The statement list that is being lowered.
    list: Option<Span>,
    loops: Vec<Span>,
}

/// A mark of an equality guard: where it holds, and what the name held before it.
#[derive(Clone)]
struct Held {
    /// The offsets where the mark holds.
    region: Range<usize>,
    held: Carried,
    clean: Vec<VariableAccess>,
}

/// Entry points, lambdas and fresh blocks.
impl Lowering {
    pub(super) fn new(
        accesses: Rc<Accesses>,
        sites: Rc<Sites>,
        view: Rc<RefCell<View>>,
        file: Rc<FileTypes>,
    ) -> Self {
        let flow = ControlFlowBuilder::with(
            Box::new(SharedAccesses(Rc::clone(&accesses))),
            Box::new(SharedSites(Rc::clone(&sites))),
        );
        Self {
            flow,
            accesses,
            sites,
            view,
            loops: file.loops.clone(),
            guards: AllowListGuards::new(file),
            frames: Vec::new(),
            held: Vec::new(),
            list: None,
        }
    }

    /// The graph of `body`, with `entry` and the sites of `parameters` recorded first.
    pub(super) fn lower(
        mut self,
        name: &str,
        entry: Vec<VariableAccess>,
        parameters: Option<&SyntaxNode>,
        body: Option<&SyntaxNode>,
        span: Span,
    ) -> Result<ControlFlowGraph, String> {
        let recorded = parameters.map_or_else(Vec::new, |list| self.sites.of(list));
        self.flow.record(entry, recorded);
        if let Some(body) = body {
            self.lower_body(body);
        }
        self.flow.build(name, span).map_err(|error| error.to_string())
    }

    fn lower_body(&mut self, body: &SyntaxNode) {
        if body.kind == "block" {
            self.block(body, None);
            return;
        }
        let (Some(value), Some(first)) = (child(body, "expression"), parts(body).first().copied()) else {
            return;
        };
        let returned = node("returnStatement", body.span, vec![first.clone(), value.clone()]);
        self.value(&returned, may_throw(value), None);
        self.flow.tries().return_from();
    }

    fn lower_split(&mut self, statement: &SyntaxNode, split: &Split<'_>, all: &[Split<'_>]) -> Vec<VariableAccess> {
        let value = Carried::of("value", split.span());
        let mut reads = Vec::new();
        if split.is_lambda() {
            if split.receiver.is_some() {
                self.receiver(statement, split, all);
            }
            self.lambda(split, &value);
        } else {
            self.statement(split.node, Some(&value));
        }
        if !RECEIVER_VALUE.contains(&split.callee.as_str()) {
            reads.push(value.read(split.span()));
        }
        if let Some(receiver) = split.receiver
            && !LAMBDA_VALUE.contains(&split.callee.as_str())
        {
            reads.push(Carried::of("receiver", receiver).read(receiver));
        }
        reads
    }

    fn lambda(&mut self, split: &Split<'_>, value: &Carried) {
        let inside = self.flow.new_block();
        let after = self.flow.new_block();
        self.flow.edge(self.flow.current(), inside, FlowEdgeKind::Normal);
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(inside);
        self.frames.push(Frame {
            callee: split.callee.clone(),
            label: split.label.clone(),
            value: value.clone(),
            after,
        });
        let lifted = self.lifted(split.node.span);
        for held in &lifted {
            let Some(access) = held.clean.first() else { continue };
            let entry = start_of(split.node.span);
            let write = VariableAccess { span: entry, ..access.clone() };
            self.carry(vec![held.held.read(entry), write], entry);
        }
        if let Some(body) = child(split.node, "statements") {
            self.tail(body, Some(value));
        }
        for held in lifted {
            self.flow.record(held.clean, Vec::new());
        }
        self.frames.pop();
        self.flow.edge(self.flow.current(), after, FlowEdgeKind::Normal);
        self.flow.move_to(after);
    }

    /// Leaves the innermost lambda named `label` with `value`; false when no lambda has the name.
    fn leave_lambda(&mut self, label: &str, value: Option<&SyntaxNode>) -> bool {
        let Some(frame) = self
            .frames
            .iter()
            .rev()
            .find(|frame| frame.label == label || frame.callee == label)
            .cloned()
        else {
            return false;
        };
        if let Some(value) = value {
            self.value(value, may_throw(value), Some(&frame.value));
        }
        self.flow.edge(self.flow.current(), frame.after, FlowEdgeKind::Normal);
        let next = self.flow.new_block();
        self.flow.move_to(next);
        true
    }

    /// Lowers the receiver of the call a lambda is passed to, then the lambda's parameters.
    fn receiver(&mut self, statement: &SyntaxNode, split: &Split<'_>, all: &[Split<'_>]) {
        let Some(region) = split.receiver else {
            return;
        };
        self.fresh();
        let mut hide = Vec::new();
        for other in all {
            hide.push(other.span());
            if let Some(inner) = other.receiver.filter(|inner| *inner != region && contains(region, *inner)) {
                hide.push(inner);
            }
        }
        let part = node("receiver", widened(region), vec![statement.clone()]);
        let part_span = part.span;
        self.view.borrow_mut().narrow(hide, Some(region), true, false);
        self.flow.add(part, false);
        self.view.borrow_mut().reset();
        let receiver = Carried::of("receiver", region);
        let mut found: Vec<VariableAccess> = all
            .iter()
            .filter(|earlier| *earlier != split && contains(region, earlier.span()))
            .map(|earlier| Carried::of("value", earlier.span()).read(earlier.span()))
            .collect();
        found.push(receiver.write(part_span));
        self.flow.record(found, Vec::new());
        self.fresh();
        self.view.borrow_mut().show_nothing();
        self.flow.add(node("parameters", part_span, Vec::new()), false);
        self.view.borrow_mut().reset();
        let mut found = vec![receiver.read(part_span)];
        found.extend(lambda_parameters(split, part_span));
        self.flow.record(found, Vec::new());
    }

    fn fresh_block(&mut self, needed: bool) {
        if needed {
            self.fresh();
        }
    }

    fn fresh(&mut self) {
        let next = self.flow.new_block();
        self.flow.edge(self.flow.current(), next, FlowEdgeKind::Normal);
        self.flow.move_to(next);
    }
}

/// The equality marks that lambdas cannot rely on.
impl Lowering {
    /// What is left of the statement list around `statement` after it.
    pub(super) fn rest_after(&self, statement: Span) -> Range<usize> {
        let end = self.list.unwrap_or(statement).end_offset();
        statement.end_offset()..end
    }

    /// Before the name of `clean` is written clean, keeps what it held for the lambdas of `region`
    /// that run when it may have been assigned again.
    pub(super) fn remember(&mut self, clean: &[VariableAccess], at: Span, region: Range<usize>) {
        let Some(access) = clean.first().filter(|access| self.accesses.reassigned(access)) else {
            return;
        };
        let held = Carried::of(&format!("held:{}", access.name), at);
        let read = VariableAccess { kind: AccessKind::Read, span: at, ..access.clone() };
        self.carry(vec![read, held.write(at)], at);
        self.held.push(Held { region, held, clean: clean.to_vec() });
    }

    /// Records the move of a value in a node of its own, which the move needs to be followed.
    fn carry(&mut self, accesses: Vec<VariableAccess>, at: Span) {
        self.view.borrow_mut().show_nothing();
        self.flow.add(node("held", widened(at), Vec::new()), false);
        self.view.borrow_mut().reset();
        self.flow.record(accesses, Vec::new());
    }

    /// The marks that do not hold in a lambda at `lambda`: those of a `var` that is assigned after
    /// the lambda starts, or in a loop around it.
    fn lifted(&self, lambda: Span) -> Vec<Held> {
        self.held
            .iter()
            .filter(|held| held.region.start <= lambda.start_offset() && lambda.end_offset() <= held.region.end)
            .filter(|held| held.clean.first().is_some_and(|access| self.accesses.assigned_later(access, lambda, &self.loops)))
            .cloned()
            .collect()
    }
}

/// Lowering statements and expressions.
impl Lowering {
    pub(super) fn block(&mut self, block: &SyntaxNode, result: Option<&Carried>) {
        if let Some(list) = child(block, "statements") {
            self.tail(list, result);
        }
    }

    pub(super) fn control_body(&mut self, body: &SyntaxNode, result: Option<&Carried>) {
        match child(body, "block") {
            Some(block) => self.block(block, result),
            None => self.statement(body, result),
        }
    }

    pub(super) fn expression(&mut self, node: &SyntaxNode, throws: bool) {
        self.value(node, throws, None);
    }

    /// The statements of `list`; the last one's value goes to `result`.
    fn tail(&mut self, list: &SyntaxNode, result: Option<&Carried>) {
        let all = children(list, "statement");
        let outer = self.list.replace(list.span);
        for (index, statement) in all.iter().enumerate() {
            self.statement(statement, if index + 1 == all.len() { result } else { None });
        }
        self.list = outer;
    }

    pub(super) fn statement(&mut self, node: &SyntaxNode, result: Option<&Carried>) {
        let construct = unwrap(node);
        let label = label_of(node);
        match construct.kind.as_str() {
            "declaration" => self.declaration(construct),
            "jumpExpression" => self.jump(construct),
            _ => {
                self.construct(construct, label.as_deref(), result);
                if let Some(guard) = self.guards.of_check(construct) {
                    let clean = self.accesses.clean(&guard.name, construct.span, after(construct.span));
                    if guard.equality {
                        self.remember(&clean, construct.span, self.rest_after(construct.span));
                    }
                    self.record_guard(clean, &guard.name, construct.span);
                }
            }
        }
    }

    pub(super) fn record_guard(&mut self, clean: Vec<VariableAccess>, name: &str, span: Span) {
        let marks = super::super::guards::mark(&clean, name, span);
        self.flow.record(clean, marks);
    }

    fn declaration(&mut self, node: &SyntaxNode) {
        let other = parts(node)
            .into_iter()
            .any(|part| LEAVING_DECLARATIONS.contains(&part.kind.as_str()));
        if !other {
            self.value(node, may_throw(node), None);
        }
    }

    fn jump(&mut self, node: &SyntaxNode) {
        let keyword = parts(node).first().map(|first| token_text(first).to_owned()).unwrap_or_default();
        if keyword == "return" {
            self.value(node, may_throw(node), None);
            self.flow.tries().return_from();
        } else if keyword == super::syntax::THROW {
            self.value(node, true, None);
            self.flow.tries().throw_out();
        } else if keyword.starts_with("break") {
            self.flow.add(node.clone(), false);
            self.flow.jumps().break_to(label_after_at(&keyword));
        } else if keyword.starts_with("continue") {
            self.flow.add(node.clone(), false);
            self.flow.jumps().continue_to(label_after_at(&keyword));
        } else {
            let value = child(node, "expression");
            if !self.leave_lambda(label_after_at(&keyword).unwrap_or_default(), value) {
                self.value(node, may_throw(node), None);
            }
        }
    }

    /// Lowers the value `node`, after its splits; `result` receives the value when given.
    pub(super) fn value(&mut self, node: &SyntaxNode, throws: bool, result: Option<&Carried>) {
        let root = unwrap(node);
        if is_construct(root) {
            self.statement(root, result);
            return;
        }
        let all = splits(node);
        let shown = if result.is_none() {
            node.clone()
        } else {
            super::syntax::node("value", widened(node.span), vec![node.clone()])
        };
        let shown_span = shown.span;
        if all.is_empty() {
            self.fresh_block(result.is_some());
            self.flow.add(shown, throws);
            if let Some(result) = result {
                self.flow.record(vec![result.write(shown_span)], Vec::new());
            }
            return;
        }
        let mut reads = Vec::new();
        for split in &all {
            let own = self.lower_split(node, split, &all);
            if !received_by_another(split, &all) {
                reads.extend(own);
            }
        }
        self.fresh_block(result.is_some());
        self.view.borrow_mut().narrow(hidden(&all), None, true, true);
        self.flow.add(shown, throws);
        self.view.borrow_mut().reset();
        if let Some(result) = result {
            reads.push(result.write(shown_span));
        }
        self.flow.record(reads, Vec::new());
    }
}

/// The writes of a lambda's parameters at the start of `part`: `this` for a receiver lambda, `it`
/// when it names none.
fn lambda_parameters(split: &Split<'_>, part: Span) -> Vec<VariableAccess> {
    let write = |name: String, declaration: Span| VariableAccess {
        name: name.into(),
        kind: AccessKind::Write,
        span: start_of(part),
        declaration,
    };
    if RECEIVER_FUNCTIONS.contains(&split.callee.as_str()) {
        return vec![write(THIS.to_owned(), split.span())];
    }
    match child(split.node, "lambdaParameters").filter(|list| !parts(list).is_empty()) {
        None => vec![write("it".to_owned(), split.span())],
        Some(list) => declarations(list)
            .into_iter()
            .map(|name| write(super::syntax::text(name), name.span))
            .collect(),
    }
}

fn received_by_another(split: &Split<'_>, all: &[Split<'_>]) -> bool {
    all.iter().any(|other| {
        other != split && other.receiver.is_some_and(|receiver| contains(receiver, split.span()))
    })
}

fn hidden(all: &[Split<'_>]) -> Vec<Span> {
    all.iter()
        .flat_map(|split| std::iter::once(split.span()).chain(split.receiver))
        .collect()
}

/// The label after the `@` of a jump keyword such as `break@outer`.
fn label_after_at(keyword: &str) -> Option<&str> {
    keyword.split_once('@').map(|(_, label)| label)
}

/// The empty point after `span`, past every offset, where a guard's clean write takes effect.
fn after(span: Span) -> Span {
    const PAST: usize = 2_147_483_647;
    let end = (span.end_line(), span.end_column(), PAST);
    super::syntax::span(end, end, span)
}
