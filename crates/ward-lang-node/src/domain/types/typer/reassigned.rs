//! What an assignment does to the narrowing of a name declared `any`: the name is `any` again from
//! there on, whatever an earlier test said of it.

use super::Typer;
use super::declared::is_function;
use super::narrowing::{contains, kind_of};
use super::tests_over::Test;
use crate::domain::types::model::TsType;
use crate::domain::types::tree::parts;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, ReferenceAccess};

const STATEMENT: &str = "statement";

/// Whether an assignment has run at a later place of the source.
enum Reach {
    Surely,
    Maybe,
    /// The place is part of what is assigned.
    NotYet,
}

impl<'t> Typer<'t> {
    /// What an assigned name declared `any` is at `node` when an assignment stands between a test
    /// over `node` and `node`: `any` when the assignment surely ran, unknown when it may have run.
    /// An assignment in a loop that holds `node` and not the test may have run too, and in a
    /// function that does not hold the test the test says nothing: both are unknown. None when no
    /// assignment undoes a test.
    pub(super) fn after_assignment(&self, node: &'t SyntaxNode, binding: &'t Binding) -> Option<TsType> {
        let tested: Vec<usize> = self
            .tests_over(node)
            .iter()
            .filter_map(|test| {
                let (Test::Condition(condition, _) | Test::Cases(condition, ..)) = test;
                self.narrows(condition, binding).then(|| condition.span.end_offset())
            })
            .collect();
        let last_test = tested.into_iter().max()?;
        if self.in_later_function(node, last_test) {
            return Some(TsType::Unknown);
        }
        let mut root = node;
        while let Some(parent) = self.model.parent(root) {
            root = parent;
        }
        let mut undone = None;
        for reference in self.model.uses_of(binding).within(&root.span) {
            let start = reference.span.start_offset();
            if reference.access != ReferenceAccess::Write || start < last_test {
                continue;
            }
            let reach = if start < node.span.start_offset() { self.reach(&reference.span, node) } else { Reach::NotYet };
            match reach {
                Reach::Surely => return Some(TsType::named("any")),
                Reach::Maybe => undone = Some(TsType::Unknown),
                Reach::NotYet if self.runs_before_again(&reference.span, node, last_test) => undone = Some(TsType::Unknown),
                Reach::NotYet => {}
            }
        }
        undone
    }

    /// Whether `condition` can narrow a name declared `any`: one of its parts is enough.
    fn narrows(&self, condition: &SyntaxNode, binding: &'t Binding) -> bool {
        let uses = self.model.uses_of(binding).within(&condition.span);
        uses.into_iter().any(|used| self.model.nodes_at(&used.span).iter().any(|name| self.narrows_any(name)))
    }

    /// Whether an assignment to the name may run between the test that ends at `test` and `node`:
    /// one before `node`, one in a loop that starts after the test and holds `node`, or any one when
    /// a function that starts after the test holds `node`. The test then says nothing any more.
    pub(super) fn assigned_since(&self, node: &'t SyntaxNode, binding: &'t Binding, test: usize) -> bool {
        if self.in_later_function(node, test) {
            return true;
        }
        let mut root = node;
        while let Some(parent) = self.model.parent(root) {
            root = parent;
        }
        let mut writes = self.model.uses_of(binding).within(&root.span).filter(|reference| reference.access == ReferenceAccess::Write);
        writes.any(|write| {
            let start = write.span.start_offset();
            let before = start >= test && start < node.span.start_offset() && !matches!(self.reach(&write.span, node), Reach::NotYet);
            before || self.runs_before_again(&write.span, node, test)
        })
    }

    /// Whether a function that starts after the last test holds `later`: it may run when the name
    /// has been assigned again.
    fn in_later_function(&self, later: &'t SyntaxNode, last_test: usize) -> bool {
        let mut current = later;
        while let Some(parent) = self.model.parent(current) {
            if is_function(parent) && parent.span.start_offset() >= last_test {
                return true;
            }
            current = parent;
        }
        false
    }

    /// Whether a loop that starts after the last test holds both `later` and the assignment at
    /// `write`: the assignment then runs before `later` is reached again.
    fn runs_before_again(&self, write: &Span, later: &'t SyntaxNode, last_test: usize) -> bool {
        let mut current = later;
        while let Some(parent) = self.model.parent(current) {
            let holds = parent.span.start_offset() <= write.start_offset() && write.end_offset() <= parent.span.end_offset();
            if parent.kind == "iterationStatement" && parent.span.start_offset() >= last_test && holds {
                return true;
            }
            current = parent;
        }
        false
    }

    /// Whether the assignment to the name at `write` has run where `later` is.
    fn reach(&self, write: &Span, later: &SyntaxNode) -> Reach {
        let Some(&written) = self.model.nodes_at(write).first() else { return Reach::Maybe };
        let mut current = written;
        while let Some(parent) = self.model.parent(current) {
            if current.kind == STATEMENT {
                // the value is computed before the name is assigned
                if contains(current, later) {
                    return if kind_of(current) == "expressionStatement" { Reach::NotYet } else { Reach::Maybe };
                }
                // a function body wraps each of its statements once more
                let list = if parts(parent).len() == 1 { self.model.parent(parent).unwrap_or(parent) } else { parent };
                let surely = kind_of(current) == "expressionStatement" && contains(list, later);
                return if surely { Reach::Surely } else { Reach::Maybe };
            }
            current = parent;
        }
        Reach::Maybe
    }
}
