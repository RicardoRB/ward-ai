//! What an assignment does to the narrowing of a name declared `any`: the name is `any` again from
//! there on, whatever an earlier test said of it.

use super::Typer;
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
    /// None when no assignment undoes a test.
    pub(super) fn after_assignment(&self, node: &'t SyntaxNode, binding: &'t Binding) -> Option<TsType> {
        let tested: Vec<usize> = self
            .tests_over(node)
            .iter()
            .filter_map(|test| {
                let (Test::Condition(condition, _) | Test::Cases(condition, ..)) = test;
                self.mentions(condition, binding).then(|| condition.span.end_offset())
            })
            .collect();
        let last_test = tested.into_iter().max()?;
        let between = |start: usize| start >= last_test && start < node.span.start_offset();
        let mut root = node;
        while let Some(parent) = self.model.parent(root) {
            root = parent;
        }
        let mut undone = None;
        for reference in self.model.uses_of(binding).within(&root.span) {
            if reference.access != ReferenceAccess::Write || !between(reference.span.start_offset()) {
                continue;
            }
            match self.reach(&reference.span, node) {
                Reach::Surely => return Some(TsType::named("any")),
                Reach::Maybe => undone = Some(TsType::Unknown),
                Reach::NotYet => {}
            }
        }
        undone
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
