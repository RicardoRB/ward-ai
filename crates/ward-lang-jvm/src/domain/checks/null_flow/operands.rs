//! Reads the expressions of one block as the null data-flow sees them: which local variable an
//! expression names, whether it is null or never null, and what a null test says about a variable.

use super::events::{Arg, NullEvent, Operand, Test};
use super::states::Nullity;
use super::syntax::{first, is_name, is_null_literal, is_string, operator};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, Span, SyntaxNode};
use ward_analysis_engine::domain::check::text;

const EXPRESSION: &str = "expression";
const NULL: &str = "null";
const EQUALS: &str = "==";
const NOT_EQUALS: &str = "!=";
const BINARY: usize = 3;
const TERNARY: usize = 5;
const CREATION: usize = 2;
const NON_NULL_WORDS: [&str; 3] = ["this", "true", "false"];

/// The locals of one block, by the span of each access.
pub(super) struct NullOperands {
    locals: BTreeMap<Span, Span>,
}

impl NullOperands {
    /// Reads the accesses of `block`, captures left out.
    pub(super) fn new(block: &BasicBlock) -> Self {
        Self {
            locals: block
                .accesses
                .iter()
                .filter(|access| access.kind != AccessKind::Capture)
                .map(|access| (access.span, access.declaration))
                .collect(),
        }
    }

    /// The declaration of the local variable written or read at `at`.
    pub(super) fn local(&self, at: Span) -> Option<Span> {
        self.locals.get(&at).copied()
    }

    /// The declaration of the local variable that `node` names.
    pub(super) fn variable_of(&self, node: &SyntaxNode) -> Option<Span> {
        (node.kind == EXPRESSION && is_name(&text(node)))
            .then(|| self.local(node.span))
            .flatten()
    }

    /// What is known about the value of `node`.
    pub(super) fn operand(&self, node: &SyntaxNode) -> Operand {
        let written = text(node);
        if is_null_literal(&written) {
            return Operand {
                is_null: true,
                ..Operand::UNKNOWN
            };
        }
        if let Some(variable) = self.variable_of(node) {
            return Operand {
                variable: Some(variable),
                ..Operand::UNKNOWN
            };
        }
        Operand {
            non_null: never_null(node, &written),
            ..Operand::UNKNOWN
        }
    }

    /// The event for a dereference of `receiver`, if it is a local variable.
    pub(super) fn dereference<'a>(
        &self,
        receiver: &'a SyntaxNode,
        method: &str,
    ) -> Option<NullEvent<'a>> {
        self.variable_of(receiver)
            .map(|variable| NullEvent::deref(variable, receiver, method))
    }

    /// The arguments of a call with what is known about each.
    pub(super) fn arguments<'a>(&self, args: &[&'a SyntaxNode]) -> Vec<Arg<'a>> {
        args.iter().map(|arg| self.argument(arg)).collect()
    }

    /// One argument with what is known about it.
    pub(super) fn argument<'a>(&self, node: &'a SyntaxNode) -> Arg<'a> {
        Arg {
            operand: self.operand(node),
            node,
        }
    }

    /// Reads `variable ==|!= null`: the variable and what each branch holds.
    pub(super) fn null_test(&self, node: &SyntaxNode) -> Option<Test> {
        let operator = operator(node);
        if operator != EQUALS && operator != NOT_EQUALS {
            return None;
        }
        let parts = &node.children;
        let null_left = text(&parts[0]) == NULL;
        let variable = self.variable_of(&parts[if null_left { 2 } else { 0 }])?;
        if !null_left && text(&parts[2]) != NULL {
            return None;
        }
        let equal = operator == EQUALS;
        let (same, other) = if equal {
            (Nullity::Null, Nullity::NonNull)
        } else {
            (Nullity::NonNull, Nullity::Null)
        };
        Some(Test {
            variable,
            on_true: Some(same),
            on_false: Some(other),
        })
    }

    /// Reads `variable instanceof T`: the variable is not null when it holds.
    pub(super) fn instance_test(&self, node: &SyntaxNode) -> Option<Test> {
        let parts = &node.children;
        if node.kind != EXPRESSION || parts.len() < BINARY || text(&parts[1]) != "instanceof" {
            return None;
        }
        self.variable_of(&parts[0]).map(|variable| Test {
            variable,
            on_true: Some(Nullity::NonNull),
            on_false: None,
        })
    }
}

fn never_null(node: &SyntaxNode, written: &str) -> bool {
    NON_NULL_WORDS.contains(&written) || is_string(written) || is_creation(node)
}

/// Whether `node` is `new ...`.
pub(super) fn is_creation(node: &SyntaxNode) -> bool {
    node.children.len() == CREATION && text(&node.children[0]) == "new"
}

/// The name of the field an assignment target names.
pub(super) fn field_name(target: &SyntaxNode) -> Option<String> {
    let written = text(target);
    let bare = written.strip_prefix("this.").unwrap_or(&written);
    is_name(bare).then(|| bare.to_owned())
}

/// The name of the method a `methodCall` node calls.
pub(super) fn method_name(invoked: &SyntaxNode) -> String {
    first(invoked, "identifier").map(text).unwrap_or_default()
}

/// Whether the expression evaluates only its first operand for sure.
pub(super) fn is_guarded(operator: &str, parts: &[SyntaxNode]) -> bool {
    operator == "&&" || operator == "||" || parts.len() == TERNARY && text(&parts[1]) == "?"
}
