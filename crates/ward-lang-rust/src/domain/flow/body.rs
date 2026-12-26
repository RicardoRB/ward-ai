//! Lowers one Rust body to its control-flow graph: blocks, `let` with `else`, loops, `if`,
//! `match`, labeled blocks, jumps, diverging calls and the `?` that leaves the function.
use super::accesses::Lowered;
use super::outcomes;
use super::results::Variables;
use super::values::{self, Leaves, Use};
use crate::domain::trees::{child, is_token, text};
use std::collections::HashSet;
use std::rc::Rc;
use ward_analysis_api::domain::error::InvalidArgument;
use ward_analysis_api::domain::ir::{
    ControlFlowBuilder, ControlFlowGraph, FlowEdgeKind, FlowSite, RETURNED_VALUE, Span, SyntaxNode, VariableAccess,
};

const BLOCK: &str = "blockExpression";
const WITH_BLOCK: &str = "expressionWithBlock";
const STRUCTURED: [&str; 5] = [
    BLOCK,
    "loopExpression",
    "ifExpression",
    "matchExpression",
    "unsafeBlockExpression",
];
const OPAQUE: [&str; 4] = [
    BLOCK,
    "closureExpression",
    "asyncBlockExpression",
    "constBlockExpression",
];
const DIVERGING_MACROS: [&str; 4] = ["panic", "unreachable", "todo", "unimplemented"];
const DIVERGING_PATHS: [&str; 6] = [
    "std::process::exit",
    "std::process::abort",
    "::std::process::exit",
    "::std::process::abort",
    "process::exit",
    "process::abort",
];
const STD_ROOTS: [&str; 4] = ["std::", "core::", "::std::", "::core::"];
const CALL_PARTS: usize = 3;
pub(super) const BODY_AFTER_ARM: usize = 2;

pub(super) struct BodyLowering<'a> {
    pub(super) flow: ControlFlowBuilder,
    pub(super) lowered: Lowered,
    pub(super) never: &'a HashSet<String>,
    /// What the value of each expression that ends a body or a `let` value is used for.
    pub(super) leaves: Leaves,
    /// The variables of the body, which a binding of a result takes apart.
    pub(super) variables: Rc<Variables>,
}

impl BodyLowering<'_> {
    /// The graph of a function body, whose entry block declares `entry`.
    pub(super) fn lower(
        mut self,
        name: &str,
        entry: Vec<VariableAccess>,
        marks: Vec<FlowSite>,
        body: &SyntaxNode,
        span: Span,
    ) -> Result<ControlFlowGraph, InvalidArgument> {
        self.flow.record(entry, marks);
        if body.kind == BLOCK {
            self.block(body);
        } else {
            self.expression(body);
        }
        self.flow.build(name, span)
    }

    /// Adds `node`, or in its place the node that binds its value to a `let` pattern.
    fn add(&mut self, node: Option<&SyntaxNode>) {
        let Some(node) = node else {
            return;
        };
        let added = match self.leaves.get(&offsets(node)) {
            Some(Use::Bound(binding)) => binding.clone(),
            _ => node.clone(),
        };
        self.flow.add(added, false);
    }

    fn lowered(&self, span: Span) {
        self.lowered.borrow_mut().push(span);
    }

    fn block(&mut self, block: &SyntaxNode) {
        let Some(statements) = child(block, "statements") else {
            return;
        };
        for part in &statements.children {
            if part.kind == "statement" {
                self.statement(part);
            } else {
                self.expression(part);
            }
        }
    }

    fn statement(&mut self, statement: &SyntaxNode) {
        let Some(inner) = statement.children.first() else {
            return;
        };
        match inner.kind.as_str() {
            "letStatement" => self.let_statement(inner),
            "expressionStatement" => {
                if let Some(expression) = inner.children.first() {
                    self.expression(expression);
                }
            }
            "macroInvocationSemi" => self.macro_statement(inner, Some(inner)),
            "item" => self.item(inner),
            _ => {}
        }
    }

    fn item(&mut self, item: &SyntaxNode) {
        let Some(found) = child(item, "macroItem") else {
            return;
        };
        if configured(item) {
            self.add(Some(item));
        } else {
            self.macro_statement(item, child(found, "macroInvocationSemi"));
        }
    }

    fn let_statement(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let value = parts
            .iter()
            .position(|p| is_token(p, "'='"))
            .and_then(|at| parts.get(at + 1));
        let control = value
            .is_some_and(|v| matches!(v.children.as_slice(), [only] if only.kind == WITH_BLOCK));
        let pattern = child(node, "patternNoTopAlt");
        let bound = control && value.zip(pattern).is_some_and(|(v, p)| values::bind(&mut self.leaves, v, p));
        match value {
            Some(value) if control => self.expression(value),
            Some(value) => self.nested(value),
            None => {}
        }
        let otherwise = child(node, BLOCK).and(pattern).zip(value).filter(|(p, v)| self.takes_apart(v, p));
        if control {
            self.add(pattern.filter(|_| !bound));
        } else if let Some((pattern, value)) = otherwise {
            self.bind(node.span, value, pattern);
        } else {
            self.flow.add(head(node), false);
        }
        self.propagates(value);
        if let Some(otherwise) = child(node, BLOCK) {
            let ok = self.flow.new_block();
            let bad = self.flow.new_block();
            self.flow.branch(ok, bad);
            self.flow.move_to(bad);
            self.block(otherwise);
            self.flow.move_to(ok);
        }
    }

    fn macro_statement(&mut self, step: &SyntaxNode, called: Option<&SyntaxNode>) {
        self.add(Some(step));
        if called.is_some_and(diverging_macro) {
            self.flow.tries().return_from();
        }
    }

    fn jump_or_step(&mut self, node: &SyntaxNode) {
        let Some(first) = node.children.first() else {
            return;
        };
        let value = child(node, "expression").filter(|_| is_token(first, "'break'"));
        match value.filter(|value| self.leaves.contains_key(&offsets(value))) {
            Some(value) => {
                self.add(Some(value));
                self.mark_returned(value);
            }
            None => self.add(Some(node)),
        }
        let label = child(node, "LIFETIME_OR_LABEL").map(text);
        if is_token(first, "'return'") {
            self.flow.tries().return_from();
        } else if is_token(first, "'break'") {
            self.flow.jumps().break_to(label.as_deref());
        } else if is_token(first, "'continue'") {
            self.flow.jumps().continue_to(label.as_deref());
        } else if self.diverges(first, node) {
            self.flow.tries().return_from();
        } else {
            self.propagates(Some(node));
        }
    }
}

/// Lowering expressions and the blocks that nest them.
impl BodyLowering<'_> {
    fn expression(&mut self, node: &SyntaxNode) {
        self.evaluate(node);
        self.mark_returned(node);
    }

    fn mark_returned(&mut self, node: &SyntaxNode) {
        if matches!(self.leaves.get(&offsets(node)), Some(Use::Returned)) {
            let mut marks = vec![values::marker(RETURNED_VALUE, node.span)];
            marks.extend(self.variables.marks(node));
            self.flow.record(Vec::new(), marks);
        }
    }

    /// Lowers `x = <block, if, match or loop>` as writes of `x` from each of its values; whether
    /// `node` is one.
    fn assigns(&mut self, node: &SyntaxNode) -> bool {
        let [target, equals, value] = node.children.as_slice() else {
            return false;
        };
        let control = matches!(value.children.as_slice(), [only] if only.kind == WITH_BLOCK);
        let plain = || text(target).chars().all(|c| c.is_alphanumeric() || c == '_');
        if !is_token(equals, "'='") || !control || !plain() || !values::bind(&mut self.leaves, value, target) {
            return false;
        }
        self.expression(value);
        self.lowered(value.span);
        self.propagates(Some(node));
        true
    }

    fn evaluate(&mut self, node: &SyntaxNode) {
        if node.kind == WITH_BLOCK {
            return self.with_block(node);
        }
        match node.children.as_slice() {
            [only] if only.kind == WITH_BLOCK => self.with_block(only),
            [] => self.add(Some(node)),
            _ if self.assigns(node) => {}
            _ => {
                self.nested(node);
                self.jump_or_step(node);
            }
        }
    }

    fn nested(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if structured(part) {
                self.with_block(part);
                self.lowered(part.span);
            } else if !OPAQUE.contains(&part.kind.as_str()) {
                self.nested(part);
            }
        }
    }

    fn with_block(&mut self, node: &SyntaxNode) {
        let Some(last) = node.children.last() else {
            return self.add(Some(node));
        };
        match last.kind.as_str() {
            BLOCK => self.labeled_or_plain(node, last),
            "loopExpression" => self.loop_expression(last),
            "ifExpression" => self.if_expression(last),
            "matchExpression" => self.match_expression(last),
            "unsafeBlockExpression" => {
                if let Some(block) = child(last, BLOCK) {
                    self.block(block);
                }
            }
            WITH_BLOCK => self.with_configuration(node, last),
            _ => self.add(Some(node)),
        }
    }

    fn with_configuration(&mut self, attributed: &SyntaxNode, inner: &SyntaxNode) {
        if !configured(attributed) {
            return self.with_block(inner);
        }
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.edge_from_current(body);
        self.edge_from_current(after);
        self.flow.move_to(body);
        self.with_block(inner);
        self.edge_from_current(after);
        self.flow.move_to(after);
    }

    fn edge_from_current(&mut self, to: usize) {
        self.flow.edge(self.flow.current(), to, FlowEdgeKind::Normal);
    }

    fn diverges(&self, first: &SyntaxNode, node: &SyntaxNode) -> bool {
        if first.kind == "macroInvocation" {
            return diverging_macro(first);
        }
        let parts = &node.children;
        first.kind == "expression"
            && parts.len() >= CALL_PARTS
            && is_token(&parts[1], "'('")
            && {
                let callee = text(first);
                DIVERGING_PATHS.contains(&callee.as_str()) || self.never.contains(&callee)
            }
    }

    fn propagates(&mut self, node: Option<&SyntaxNode>) {
        if node.is_some_and(has_question) {
            self.flow.edge(
                self.flow.current(),
                ControlFlowBuilder::EXIT,
                FlowEdgeKind::Normal,
            );
        }
    }
}

/// Binding the patterns of results.
impl BodyLowering<'_> {
    /// Adds the condition of an `if` or `while`; the pattern of an `if let` on a result that can be
    /// taken apart is bound from what its half comes from.
    fn condition(&mut self, node: Option<&SyntaxNode>) {
        let parts = node.map(|n| n.children.as_slice()).unwrap_or_default();
        if let [keyword, pattern, equals, subject] = parts
            && is_token(keyword, "'let'")
            && is_token(equals, "'='")
            && self.takes_apart(subject, pattern)
        {
            self.add(Some(subject));
            self.bind(keyword.span, subject, pattern);
            return;
        }
        self.add(node);
    }

    fn bind(&mut self, keyword: Span, subject: &SyntaxNode, pattern: &SyntaxNode) {
        let bindings = values::arm_bindings(keyword, subject, pattern, &self.variables);
        let several = bindings.len() > 1;
        for binding in bindings {
            // a binding from an earlier statement has to be alone in its block: a source found there
            // would else be written where that statement is
            if several || binding.span.start_offset() < keyword.start_offset() {
                let own = self.flow.new_block();
                self.edge_from_current(own);
                self.flow.move_to(own);
            }
            self.add(Some(&binding));
        }
    }

    fn takes_apart(&self, subject: &SyntaxNode, pattern: &SyntaxNode) -> bool {
        outcomes::pattern_half(pattern).is_some_and(|half| {
            !matches!(self.variables.sources(subject, half).as_slice(), [only] if only.node.span == subject.span)
        })
    }
}

/// Lowering loops and branches.
impl BodyLowering<'_> {
    fn loop_expression(&mut self, node: &SyntaxNode) {
        let label = child(node, "loopLabel").map(label_of);
        for part in &node.children {
            match part.kind.as_str() {
                "infiniteLoopExpression" => self.infinite(part, label.as_deref()),
                "predicateLoopExpression" => self.while_loop(part, label.as_deref()),
                "iteratorLoopExpression" => self.for_loop(part, label.as_deref()),
                _ => {}
            }
        }
    }

    fn infinite(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let header = self.flow.new_block();
        let after = self.flow.new_block();
        self.edge_from_current(header);
        self.flow.move_to(header);
        let block = child(node, BLOCK);
        if block.is_some_and(|b| breaks_in_macro(b, false)) {
            // The arms of a macro such as select! are tokens, so its break is not lowered as a jump.
            self.flow.edge(header, after, FlowEdgeKind::Normal);
        }
        self.loop_body(block, label, after, header);
        self.flow.move_to(after);
    }

    fn while_loop(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.edge_from_current(header);
        self.flow.move_to(header);
        self.condition(child(node, "expression"));
        self.flow.branch(body, after);
        self.flow.move_to(body);
        self.loop_body(child(node, BLOCK), label, after, header);
        self.flow.move_to(after);
    }

    fn for_loop(&mut self, node: &SyntaxNode, label: Option<&str>) {
        let header = self.flow.new_block();
        let body = self.flow.new_block();
        let after = self.flow.new_block();
        self.edge_from_current(header);
        self.flow.move_to(header);
        self.flow.branch(body, after);
        self.flow.move_to(body);
        if let (Some(pattern), Some(iterable)) = (child(node, "pattern"), child(node, "expression")) {
            let span = Span::new(
                pattern.span.start_line(),
                pattern.span.start_column(),
                iterable.span.end_line(),
                iterable.span.end_column(),
                pattern.span.start_offset(),
                iterable.span.end_offset(),
            )
            .unwrap_or(pattern.span);
            let mut header_node = SyntaxNode::leaf("forHeader", span);
            header_node.children = vec![pattern.clone(), iterable.clone()].into();
            self.flow.add(header_node, false);
        }
        self.loop_body(child(node, BLOCK), label, after, header);
        self.flow.move_to(after);
    }

    fn loop_body(&mut self, block: Option<&SyntaxNode>, label: Option<&str>, after: usize, test: usize) {
        self.flow.jumps().push_loop(label, after, test);
        if let Some(block) = block {
            self.block(block);
        }
        self.flow.jumps().pop_frame();
        self.flow.edge(self.flow.current(), test, FlowEdgeKind::Normal);
    }

    fn labeled_or_plain(&mut self, node: &SyntaxNode, block: &SyntaxNode) {
        let Some(label) = child(node, "loopLabel") else {
            return self.block(block);
        };
        let after = self.flow.new_block();
        self.flow.jumps().push_label(&label_of(label), after);
        self.block(block);
        self.flow.jumps().pop_frame();
        self.edge_from_current(after);
        self.flow.move_to(after);
    }

    fn if_expression(&mut self, node: &SyntaxNode) {
        let then = self.flow.new_block();
        let otherwise = self.flow.new_block();
        let after = self.flow.new_block();
        self.condition(child(node, "expression"));
        self.flow.branch(then, otherwise);
        self.flow.move_to(then);
        if let Some(block) = child(node, BLOCK) {
            self.block(block);
        }
        self.edge_from_current(after);
        self.flow.move_to(otherwise);
        let parts = &node.children;
        for (index, part) in parts.iter().enumerate() {
            if is_token(part, "'else'")
                && let Some(branch) = parts.get(index + 1)
            {
                if branch.kind == BLOCK {
                    self.block(branch);
                } else {
                    self.if_expression(branch);
                }
            }
        }
        self.edge_from_current(after);
        self.flow.move_to(after);
    }

    fn match_expression(&mut self, node: &SyntaxNode) {
        self.add(child(node, "expression"));
        let subject = self.flow.current();
        let after = self.flow.new_block();
        match child(node, "matchArms") {
            None => self.flow.edge(subject, after, FlowEdgeKind::Normal),
            Some(arms) => self.arms(node, arms, subject, after),
        }
        self.flow.move_to(after);
    }

    fn arms(&mut self, node: &SyntaxNode, arms: &SyntaxNode, subject: usize, after: usize) {
        let subject_of = child(node, "expression");
        let keyword = node.children.first().map_or(node.span, |k| k.span);
        let parts = &arms.children;
        for (index, part) in parts.iter().enumerate() {
            if part.kind != "matchArm" {
                continue;
            }
            let arm = self.flow.new_block();
            self.flow.edge(subject, arm, FlowEdgeKind::Normal);
            self.flow.move_to(arm);
            if let (Some(subject), Some(pattern)) = (subject_of, child(part, "pattern")) {
                self.bind(keyword, subject, pattern);
            }
            self.add(child(part, "matchArmGuard"));
            let body = &parts[(index + BODY_AFTER_ARM).min(parts.len() - 1)];
            let body = if body.kind == "matchArmExpression" {
                body.children.first().unwrap_or(body)
            } else {
                body
            };
            self.expression(body);
            self.edge_from_current(after);
        }
    }
}

pub(super) fn offsets(node: &SyntaxNode) -> (usize, usize) {
    (node.span.start_offset(), node.span.end_offset())
}

/// The `let` without its `else` block, which runs only on the branch that does not match: its
/// accesses are not those of the statement (#1077).
fn head(node: &SyntaxNode) -> SyntaxNode {
    let Some(split) = node.children.iter().position(|c| is_token(c, "'else'")) else {
        return node.clone();
    };
    let kept = &node.children[..split];
    let end = kept.last().map_or(node.span, |last| last.span);
    let span = Span::new(
        node.span.start_line(),
        node.span.start_column(),
        end.end_line(),
        end.end_column(),
        node.span.start_offset(),
        end.end_offset(),
    )
    .unwrap_or(node.span);
    SyntaxNode {
        kind: node.kind.clone(),
        span,
        fields: node.fields.clone(),
        children: kept.to_vec().into(),
    }
}

fn structured(node: &SyntaxNode) -> bool {
    node.kind == WITH_BLOCK
        && node
            .children
            .last()
            .is_some_and(|last| STRUCTURED.contains(&last.kind.as_str()) || structured(last))
}

pub(super) fn label_of(label: &SyntaxNode) -> String {
    text(label).replace(':', "").trim().to_owned()
}

/// Whether an attribute of `node` gates it on a configuration.
fn configured(node: &SyntaxNode) -> bool {
    node.children
        .iter()
        .filter(|c| c.kind == "outerAttribute")
        .any(|attribute| text(attribute).starts_with("#[cfg("))
}

pub(super) fn diverging_macro(called: &SyntaxNode) -> bool {
    let Some(path) = child(called, "simplePath") else {
        return false;
    };
    let written = text(path);
    let bare = STD_ROOTS
        .iter()
        .find_map(|root| written.strip_prefix(root))
        .unwrap_or(&written);
    DIVERGING_MACROS.contains(&bare)
}

fn breaks_in_macro(node: &SyntaxNode, in_macro: bool) -> bool {
    if in_macro && is_token(node, "'break'") {
        return true;
    }
    let inside = in_macro || node.kind == "macroInvocation" || node.kind == "macroInvocationSemi";
    node.children.iter().any(|c| breaks_in_macro(c, inside))
}

fn has_question(node: &SyntaxNode) -> bool {
    if node.kind == "closureExpression" || node.kind == "asyncBlockExpression" {
        return false;
    }
    let here = node.kind == "expression"
        && node.children.last().is_some_and(|last| is_token(last, "'?'"));
    here || node.children.iter().any(has_question)
}
