//! The members of a type that one test keeps. A test that cannot be read gives none, and the name
//! is then unknown: a test is never guessed at.

use super::Typer;
use super::any::only_any;
use super::compare::Comparison;
use crate::domain::types::exprs::member_name;
use crate::domain::types::model::TsType;
use crate::domain::types::tree::{parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::Binding;

/// The operators whose outcome says nothing of a name of type `any`.
const ANY_KEEPERS: [&str; 9] = ["in", "instanceof", "<", ">", "<=", ">=", "??", ".", "?."];

/// What a test reads: the name itself, or one of its properties.
pub(super) enum Subject {
    Name,
    Property(String),
}

impl<'t> Typer<'t> {
    /// The members that `test` having the outcome `outcome` keeps of `members`.
    pub(super) fn keep(&self, members: Vec<TsType>, test: &'t SyntaxNode, outcome: bool, binding: &Binding) -> Option<Vec<TsType>> {
        if !self.mentions(test, binding) {
            return Some(members);
        }
        if let Some(subject) = self.subject(test, binding) {
            return self.truthy(members, &subject, outcome);
        }
        let found = parts(test);
        match found.as_slice() {
            [only] => self.keep(members, only, outcome, binding),
            [open, inner, _] if text(open) == "(" => self.keep(members, inner, outcome, binding),
            [not, operand] if text(not) == "!" => self.keep(members, operand, !outcome, binding),
            [_, arguments] if arguments.kind == "arguments" => self.predicate(members, (test, arguments), outcome, binding),
            [left, operator, right] => self.binary(members, (left, &text(operator), right), outcome, binding),
            // `v[key]`
            [_, open, ..] if text(open) == "[" && only_any(&members) => Some(members),
            _ => None,
        }
    }

    /// Whether `node` reads the name.
    pub(super) fn mentions(&self, node: &SyntaxNode, binding: &Binding) -> bool {
        self.model.references_to(binding).any(|reference| {
            reference.span.start_offset() >= node.span.start_offset() && reference.span.end_offset() <= node.span.end_offset()
        })
    }

    /// Whether `expression` is the name, or `name.property`.
    pub(super) fn subject(&self, expression: &SyntaxNode, binding: &Binding) -> Option<Subject> {
        if self.is_name(expression, binding) {
            return Some(Subject::Name);
        }
        match parts(expression).as_slice() {
            [only] => self.subject(only, binding),
            found => {
                let name = member_name(found)?;
                self.is_name(found[0], binding).then_some(Subject::Property(name))
            }
        }
    }

    pub(super) fn is_name(&self, expression: &SyntaxNode, binding: &Binding) -> bool {
        self.model.references_to(binding).any(|reference| reference.span == expression.span)
            || matches!(parts(expression).as_slice(), [only] if self.is_name(only, binding))
    }

    fn binary(
        &self,
        members: Vec<TsType>,
        (left, operator, right): (&'t SyntaxNode, &str, &'t SyntaxNode),
        outcome: bool,
        binding: &Binding,
    ) -> Option<Vec<TsType>> {
        match operator {
            "&&" => self.combined(members, (left, right), (outcome, outcome), binding),
            "||" => self.combined(members, (left, right), (outcome, !outcome), binding),
            "===" | "==" | "!==" | "!=" => {
                let (read, value) = if self.mentions(left, binding) { (left, right) } else { (right, left) };
                let comparison = Comparison { equal: outcome != operator.starts_with('!'), loose: operator.len() == 2 };
                self.compared(members, (read, value), comparison, binding)
            }
            "instanceof" if self.is_name(left, binding) => self.instance(members, right, outcome),
            _ if ANY_KEEPERS.contains(&operator) && only_any(&members) => Some(members),
            _ => None,
        }
    }

    /// Both operands having `outcome`, when `every` (`a && b` held, `a || b` failed); else what
    /// `a` having it keeps, with what `b` having it keeps when `a` did not.
    fn combined(
        &self,
        members: Vec<TsType>,
        (left, right): (&'t SyntaxNode, &'t SyntaxNode),
        (outcome, every): (bool, bool),
        binding: &Binding,
    ) -> Option<Vec<TsType>> {
        if every {
            let first = self.keep(members, left, outcome, binding)?;
            return self.keep(first, right, outcome, binding);
        }
        let mut kept = self.keep(members.clone(), left, outcome, binding)?;
        let past = self.keep(members, left, !outcome, binding)?;
        add(&mut kept, self.keep(past, right, outcome, binding)?);
        Some(kept)
    }
}

/// `more` added to `members`, each once.
pub(super) fn add(members: &mut Vec<TsType>, more: Vec<TsType>) {
    for member in more {
        if !members.iter().any(|seen| seen.print() == member.print()) {
            members.push(member);
        }
    }
}
